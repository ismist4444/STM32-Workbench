//! multi.rs — 逗号分隔调试输入的通用解析模块（无外部依赖）。
//!
//! 规则：
//! - 每项先去除首尾空白，再交给 `validate` 校验；即使整个输入为空（或仅空白），也会以 `""` 调用一次 `validate`，由校验器决定默认值。
//! - 非空输入中，逗号之间（包括首尾）出现空白项视为错误。
//! - 校验器返回 `Ok("")` 的项会被过滤掉。
//! - 结果按校验后的值去重，并保持首次出现的顺序。
//! - 去重、过滤后的结果数量超过 `limit` 时返回错误。
//! - 所有错误消息均为中文。

use std::collections::HashSet;

/// 解析逗号分隔的调试输入。
///
/// 每个去空白后的项都会经过 `validate` 校验；空项、校验失败、超过 `limit`
/// 均返回中文错误信息。
pub fn parse(
    s: &str,
    limit: usize,
    validate: fn(&str) -> Result<String, String>,
) -> Result<Vec<String>, String> {
    let trimmed_all = s.trim();
    let whole_empty = trimmed_all.is_empty();

    let parts: Vec<&str> = if whole_empty {
        vec![""]
    } else {
        trimmed_all.split(',').collect()
    };

    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (idx, raw) in parts.into_iter().enumerate() {
        let item = raw.trim();

        if item.is_empty() && !whole_empty {
            return Err(format!("第 {} 项为空：逗号之间不能出现空项", idx + 1));
        }

        let value = validate(item).map_err(|e| {
            if whole_empty {
                format!("输入校验失败: {}", e)
            } else {
                format!("第 {} 项“{}”校验失败: {}", idx + 1, item, e)
            }
        })?;

        if value.is_empty() {
            continue;
        }

        if seen.insert(value.clone()) {
            if out.len() >= limit {
                return Err(format!("项目数量超过限制：最多允许 {} 项", limit));
            }
            out.push(value);
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn identity(item: &str) -> Result<String, String> {
        Ok(item.to_string())
    }

    fn upper(item: &str) -> Result<String, String> {
        Ok(item.to_uppercase())
    }

    fn default_hello(item: &str) -> Result<String, String> {
        if item.is_empty() {
            Ok("default".to_string())
        } else {
            Ok(item.to_string())
        }
    }

    fn reject_bad(item: &str) -> Result<String, String> {
        if item == "bad" {
            Err("非法值".to_string())
        } else {
            Ok(item.to_string())
        }
    }

    fn drop_skip(item: &str) -> Result<String, String> {
        if item == "skip" {
            Ok(String::new())
        } else {
            Ok(item.to_string())
        }
    }

    fn no_space_allowed(item: &str) -> Result<String, String> {
        if item.chars().any(char::is_whitespace) {
            Err("包含空白".to_string())
        } else {
            Ok(item.to_string())
        }
    }

    fn always_err(_item: &str) -> Result<String, String> {
        Err("不允许为空".to_string())
    }

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn counting(item: &str) -> Result<String, String> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        Ok(item.to_string())
    }

    #[test]
    fn parses_trims_and_keeps_order() {
        assert_eq!(
            parse(" a , b ,c ", 10, identity).unwrap(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn dedups_preserving_first_order() {
        assert_eq!(
            parse("a,b,a,c,b", 10, identity).unwrap(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn dedup_uses_validated_value() {
        assert_eq!(parse("a,A,b", 10, upper).unwrap(), vec!["A", "B"]);
    }

    #[test]
    fn empty_whole_input_calls_validator_with_empty() {
        assert_eq!(parse("", 5, default_hello).unwrap(), vec!["default"]);
        assert_eq!(parse("   ", 5, default_hello).unwrap(), vec!["default"]);
        assert_eq!(parse("", 5, identity).unwrap(), Vec::<String>::new());
        assert_eq!(parse("", 5, drop_skip).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn empty_whole_input_error_is_chinese_wrapped() {
        let err = parse("", 5, always_err).unwrap_err();
        assert!(err.contains("校验失败"), "err={err}");
        assert!(err.contains("不允许为空"), "err={err}");
    }

    #[test]
    fn rejects_empty_between_commas() {
        for input in ["a,,b", ",a", "a,", ",", "a, ,b"].iter() {
            let err = parse(input, 10, identity).unwrap_err();
            assert!(err.contains("为空"), "input={input} err={err}");
        }
        assert!(parse("a,,b", 10, identity)
            .unwrap_err()
            .contains("第 2 项"));
    }

    #[test]
    fn wraps_validation_error_in_chinese() {
        let err = parse("ok,bad", 10, reject_bad).unwrap_err();
        assert!(err.contains("第 2 项"), "err={err}");
        assert!(err.contains("校验失败"), "err={err}");
        assert!(err.contains("bad"), "err={err}");
        assert!(err.contains("非法值"), "err={err}");
    }

    #[test]
    fn filters_empty_validated_results() {
        assert_eq!(
            parse("a,skip,b", 10, drop_skip).unwrap(),
            vec!["a", "b"]
        );
    }

    #[test]
    fn limit_checked_on_final_items() {
        assert_eq!(parse("a,b", 2, identity).unwrap(), vec!["a", "b"]);

        let err = parse("a,b,c", 2, identity).unwrap_err();
        assert!(err.contains("超过限制"), "err={err}");
        assert!(err.contains("2"), "err={err}");

        // 重复项与被过滤项不占用限额
        assert_eq!(
            parse("a,a,skip,b", 2, drop_skip).unwrap(),
            vec!["a", "b"]
        );
    }

    #[test]
    fn zero_limit_rejects_any_item() {
        assert_eq!(parse("", 0, identity).unwrap(), Vec::<String>::new());
        assert_eq!(parse("", 0, drop_skip).unwrap(), Vec::<String>::new());
        assert!(parse("", 0, default_hello)
            .unwrap_err()
            .contains("超过限制"));
        assert!(parse("a", 0, identity).is_err());
    }

    #[test]
    fn validator_receives_trimmed_items() {
        assert_eq!(
            parse("  a  ,\tb\n", 5, no_space_allowed).unwrap(),
            vec!["a", "b"]
        );
    }

    #[test]
    fn validates_every_item_including_duplicates() {
        CALLS.store(0, Ordering::SeqCst);
        let out = parse("a,a,b,c", 10, counting).unwrap();
        assert_eq!(out, vec!["a", "b", "c"]);
        assert_eq!(CALLS.load(Ordering::SeqCst), 4);
    }
}
