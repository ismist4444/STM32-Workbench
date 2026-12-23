//! Keil uVision 工程文件（`.uvprojx` / `.uvproj`）解析模块。
//!
//! 只依赖 `xml-rs` 0.8，对外提供 [`parse`] 以及 [`Target`] / [`Entry`]。
//! 解析规则：
//! * `Target` 来自 `Targets/Target`，按文档顺序；
//! * `name` 取 `TargetName`，`device` 取 `TargetOption/TargetCommonOption/Device`；
//! * `defines` / `includes` 只取 `TargetOption/TargetArmAds/Cads/VariousControls`
//!   下的 `Define` / `IncludePath`（忽略 `Aads` 与文件级覆盖）；
//! * 文件按 `Groups/Group/Files/File` 文档顺序展开，`FilePath` 解码 XML 转义；
//! * 文件 `FileOption/CommonProperty/IncludeInBuild` 为 `0`，或所在分组
//!   `GroupOption/CommonProperty/IncludeInBuild` 为 `0` 时，`excluded = true`；
//! * 拒绝 DTD / 实体声明、结构畸形以及超出大小限制的输入，错误信息为中文。

use xml::reader::{EventReader, XmlEvent};

/// 单个编译目标（Target）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// `TargetName` 文本。
    pub name: String,
    /// `TargetOption/TargetCommonOption/Device` 文本。
    pub device: String,
    /// `TargetOption/TargetArmAds/Cads/VariousControls/Define` 文本。
    pub defines: String,
    /// `TargetOption/TargetArmAds/Cads/VariousControls/IncludePath` 文本。
    pub includes: String,
    /// 按文档顺序展开的文件条目。
    pub files: Vec<Entry>,
}

/// 一个源文件条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 所属分组名（`GroupName`）。
    pub group: String,
    /// `FilePath` 文本，XML 转义已还原，相对路径写法保持原样。
    pub path: String,
    /// 是否被排除：文件自身或所在分组的 `IncludeInBuild` 为 `0`。
    pub excluded: bool,
}

/// 输入文本的最大字节数。
const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
/// 元素嵌套最大层数。
const MAX_DEPTH: usize = 64;
/// 元素总数上限。
const MAX_ELEMENTS: usize = 200_000;
/// 所有文本节点累计字节数上限。
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;

/// 极简元素树，只保留本地名、直接文本与子元素。
#[derive(Debug)]
struct Elem {
    name: String,
    text: String,
    children: Vec<Elem>,
}

impl Elem {
    fn child(&self, name: &str) -> Option<&Elem> {
        self.children.iter().find(|c| c.name == name)
    }

    fn child_path(&self, path: &[&str]) -> Option<&Elem> {
        let mut cur = self;
        for seg in path {
            cur = cur.child(seg)?;
        }
        Some(cur)
    }

    fn child_text(&self, path: &[&str]) -> String {
        match self.child_path(path) {
            Some(e) => clean(&e.text),
            None => String::new(),
        }
    }

    /// 指定路径下文本（去空白后）是否为 `0`；节点缺失时为 `false`。
    fn child_is_zero(&self, path: &[&str]) -> bool {
        match self.child_path(path) {
            Some(e) => is_zero(&e.text),
            None => false,
        }
    }
}

/// 解析 `.uvprojx` / `.uvproj` 文本，返回按文档顺序排列的所有 Target。
pub fn parse(text: &str) -> Result<Vec<Target>, String> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "工程文件过大：已超过 {} 字节上限，拒绝解析",
            MAX_INPUT_BYTES
        ));
    }
    if text.trim().is_empty() {
        return Err("工程文件为空，无法解析".to_string());
    }

    reject_dtd(text)?;

    let root = build_tree(text)?;
    if root.name != "Project" {
        return Err(format!("工程文件根元素应为 Project，实际为 {}", root.name));
    }

    let targets_node = match root.child("Targets") {
        Some(node) => node,
        None => return Err("工程文件缺少 Targets 节点".to_string()),
    };

    let mut targets: Vec<Target> = Vec::new();
    for node in &targets_node.children {
        if node.name == "Target" {
            targets.push(parse_target(node));
        }
    }
    if targets.is_empty() {
        return Err("工程文件中未找到任何 Target 节点".to_string());
    }
    Ok(targets)
}

fn parse_target(node: &Elem) -> Target {
    let name = node.child_text(&["TargetName"]);
    let device = node.child_text(&["TargetOption", "TargetCommonOption", "Device"]);
    let defines = node.child_text(&[
        "TargetOption",
        "TargetArmAds",
        "Cads",
        "VariousControls",
        "Define",
    ]);
    let includes = node.child_text(&[
        "TargetOption",
        "TargetArmAds",
        "Cads",
        "VariousControls",
        "IncludePath",
    ]);

    let mut files: Vec<Entry> = Vec::new();
    if let Some(groups) = node.child("Groups") {
        collect_groups(groups, "", &mut files);
    }

    Target {
        name,
        device,
        defines,
        includes,
        files,
    }
}

/// 递归收集分组下的文件；`prefix` 仅在出现嵌套分组时用于拼出层级名。
fn collect_groups(parent: &Elem, prefix: &str, out: &mut Vec<Entry>) {
    for group in parent.children.iter().filter(|c| c.name == "Group") {
        let own_name = group.child_text(&["GroupName"]);
        let group_name = if prefix.is_empty() {
            own_name
        } else if own_name.is_empty() {
            prefix.to_string()
        } else {
            format!("{}/{}", prefix, own_name)
        };

        let group_excluded = group.child_is_zero(&["GroupOption", "CommonProperty", "IncludeInBuild"]);

        if let Some(files) = group.child("Files") {
            for file in files.children.iter().filter(|c| c.name == "File") {
                let path = file.child_text(&["FilePath"]);
                if path.is_empty() {
                    // 没有路径的 File 无法构成有效条目，跳过。
                    continue;
                }
                let file_excluded =
                    file.child_is_zero(&["FileOption", "CommonProperty", "IncludeInBuild"]);
                out.push(Entry {
                    group: group_name.clone(),
                    path,
                    excluded: group_excluded || file_excluded,
                });
            }
        }

        // Keil 通常不嵌套 Group，这里做容错处理。
        collect_groups(group, &group_name, out);
    }
}

/// 拒绝 DTD 与实体声明：扫描时跳过注释、CDATA 与处理指令，避免误判。
fn reject_dtd(text: &str) -> Result<(), String> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"<!--") {
            match find_seq(bytes, i + 4, b"-->") {
                Some(p) => {
                    i = p + 3;
                    continue;
                }
                // 未闭合的注释交给 XML 解析器报错。
                None => return Ok(()),
            }
        }
        if bytes[i..].starts_with(b"<![CDATA[") {
            match find_seq(bytes, i + 9, b"]]>") {
                Some(p) => {
                    i = p + 3;
                    continue;
                }
                None => return Ok(()),
            }
        }
        if bytes[i..].starts_with(b"<?") {
            match find_seq(bytes, i + 2, b"?>") {
                Some(p) => {
                    i = p + 2;
                    continue;
                }
                None => return Ok(()),
            }
        }
        if bytes[i..].starts_with(b"<!") {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            let name = &text[i + 2..j];
            if !name.is_empty()
                && (name.eq_ignore_ascii_case("DOCTYPE")
                    || name.eq_ignore_ascii_case("ENTITY")
                    || name.eq_ignore_ascii_case("ELEMENT")
                    || name.eq_ignore_ascii_case("ATTLIST")
                    || name.eq_ignore_ascii_case("NOTATION"))
            {
                return Err("工程文件包含 DTD 或实体声明，出于安全原因拒绝解析".to_string());
            }
        }
        i += 1;
    }
    Ok(())
}

fn find_seq(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || from >= hay.len() || hay.len() - from < needle.len() {
        return None;
    }
    let mut i = from;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// 用 xml-rs 事件流构建元素树，同时施加深度、节点数与文本量限制。
fn build_tree(text: &str) -> Result<Elem, String> {
    let parser = EventReader::new(text.as_bytes());
    let mut stack: Vec<Elem> = Vec::new();
    let mut root: Option<Elem> = None;
    let mut element_count: usize = 0;
    let mut text_bytes: usize = 0;

    for event in parser {
        let event = event.map_err(|e| format!("XML 解析错误：{}", e))?;
        match event {
            XmlEvent::StartElement { name, .. } => {
                element_count += 1;
                if element_count > MAX_ELEMENTS {
                    return Err(format!(
                        "XML 元素数量过多：超过 {} 个节点上限",
                        MAX_ELEMENTS
                    ));
                }
                if stack.len() + 1 > MAX_DEPTH {
                    return Err(format!("XML 嵌套层级过深：超过 {} 层上限", MAX_DEPTH));
                }
                stack.push(Elem {
                    name: name.local_name,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            XmlEvent::EndElement { .. } => {
                let finished = match stack.pop() {
                    Some(e) => e,
                    None => return Err("XML 结构错误：出现多余的结束标签".to_string()),
                };
                match stack.last_mut() {
                    Some(parent) => parent.children.push(finished),
                    None => {
                        if root.is_some() {
                            return Err("XML 结构错误：存在多个根元素".to_string());
                        }
                        root = Some(finished);
                    }
                }
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) => {
                text_bytes = text_bytes.saturating_add(s.len());
                if text_bytes > MAX_TEXT_BYTES {
                    return Err(format!(
                        "XML 文本内容过大：超过 {} 字节上限",
                        MAX_TEXT_BYTES
                    ));
                }
                match stack.last_mut() {
                    Some(current) => current.text.push_str(&s),
                    None => {
                        if !s.trim().is_empty() {
                            return Err(if root.is_some() {
                                "XML 结构错误：根元素之后出现多余内容".to_string()
                            } else {
                                "XML 结构错误：根元素之前出现多余内容".to_string()
                            });
                        }
                    }
                }
            }
            XmlEvent::Whitespace(s) => {
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&s);
                }
            }
            XmlEvent::StartDocument { .. }
            | XmlEvent::EndDocument
            | XmlEvent::ProcessingInstruction { .. }
            | XmlEvent::Comment(_) => {}
        }
    }

    if !stack.is_empty() {
        return Err("XML 结构错误：存在未闭合的元素".to_string());
    }
    root.ok_or_else(|| "XML 结构错误：未找到根元素".to_string())
}

fn clean(s: &str) -> String {
    s.trim().to_string()
}

fn is_zero(s: &str) -> bool {
    s.trim() == "0"
}

#[cfg(test)]
mod tests {
    use super::*;

    const UVPROJX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<Project xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="project_projx.xsd">

  <SchemaVersion>2.1</SchemaVersion>
  <Header>### uVision Project, (C) Keil Software</Header>

  <Targets>
    <Target>
      <TargetName>STM32-Debug</TargetName>
      <ToolsetNumber>0x4</ToolsetNumber>
      <ToolsetName>ARM-ADS</ToolsetName>
      <TargetOption>
        <TargetCommonOption>
          <Device>STM32F103VE</Device>
          <Vendor>STMicroelectronics</Vendor>
          <Cpu>IRAM(0x20000000,0x00010000) IROM(0x08000000,0x00080000) CPUTYPE("Cortex-M3")</Cpu>
          <OutputDirectory>.\Objects\</OutputDirectory>
        </TargetCommonOption>
        <TargetArmAds>
          <ArmAdsMisc>
            <useUlib>1</useUlib>
          </ArmAdsMisc>
          <Cads>
            <interw>1</interw>
            <VariousControls>
              <MiscControls></MiscControls>
              <Define>USE_STDPERIPH_DRIVER, STM32F10X_HD</Define>
              <Undefine></Undefine>
              <IncludePath>.\Inc;..\Lib\CMSIS</IncludePath>
            </VariousControls>
          </Cads>
          <Aads>
            <interw>1</interw>
            <VariousControls>
              <MiscControls></MiscControls>
              <Define>ASM_DEFINE</Define>
              <Undefine></Undefine>
              <IncludePath>.\AsmInc</IncludePath>
            </VariousControls>
          </Aads>
          <LDads>
            <umfTarg>1</umfTarg>
          </LDads>
        </TargetArmAds>
      </TargetOption>
      <Groups>
        <Group>
          <GroupName>Source</GroupName>
          <Files>
            <File>
              <FileName>main.c</FileName>
              <FileType>1</FileType>
              <FilePath>.\src\main.c</FilePath>
            </File>
            <File>
              <FileName>startup.s</FileName>
              <FileType>2</FileType>
              <FilePath>.\src\startup.s</FilePath>
              <FileOption>
                <CommonProperty>
                  <UseCPPCompiler>2</UseCPPCompiler>
                  <IncludeInBuild>0</IncludeInBuild>
                </CommonProperty>
                <FileArmAds>
                  <Cads>
                    <VariousControls>
                      <Define>FILE_LEVEL_DEFINE</Define>
                      <IncludePath>.\FileInc</IncludePath>
                    </VariousControls>
                  </Cads>
                </FileArmAds>
              </FileOption>
            </File>
          </Files>
        </Group>
        <Group>
          <GroupName>Lib</GroupName>
          <GroupOption>
            <CommonProperty>
              <UseCPPCompiler>2</UseCPPCompiler>
              <IncludeInBuild>0</IncludeInBuild>
            </CommonProperty>
          </GroupOption>
          <Files>
            <File>
              <FileName>lib_a.c</FileName>
              <FileType>1</FileType>
              <FilePath>.\lib\a.c</FilePath>
            </File>
          </Files>
        </Group>
      </Groups>
    </Target>
    <Target>
      <TargetName>STM32-Release</TargetName>
      <TargetOption>
        <TargetCommonOption>
          <Device>STM32F103ZE</Device>
        </TargetCommonOption>
        <TargetArmAds>
          <Cads>
            <VariousControls>
              <Define>NDEBUG</Define>
              <IncludePath>.\Inc</IncludePath>
            </VariousControls>
          </Cads>
        </TargetArmAds>
      </TargetOption>
    </Target>
  </Targets>
</Project>
"#;

    const UVPROJ: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<Project xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="project_proj.xsd">
  <SchemaVersion>1.1</SchemaVersion>
  <Header>### uVision Project, (C) Keil Software</Header>
  <Targets>
    <Target>
      <TargetName>Target &amp; Test</TargetName>
      <TargetOption>
        <TargetCommonOption>
          <Device>STM32F407VG</Device>
        </TargetCommonOption>
        <TargetArmAds>
          <Cads>
            <VariousControls>
              <Define>A&amp;B, C&lt;D</Define>
              <IncludePath>.\Inc &amp; More;..\x</IncludePath>
            </VariousControls>
          </Cads>
        </TargetArmAds>
      </TargetOption>
      <Groups>
        <Group>
          <GroupName>App&lt;1&gt;</GroupName>
          <Files>
            <File>
              <FileName>a&amp;b.c</FileName>
              <FileType>1</FileType>
              <FilePath>.\src\a&amp;b.c</FilePath>
            </File>
          </Files>
        </Group>
      </Groups>
    </Target>
  </Targets>
</Project>
"#;

    #[test]
    fn parses_uvprojx_targets_and_files() {
        let targets = parse(UVPROJX).expect("应能解析 uvprojx");
        assert_eq!(targets.len(), 2);

        let t = &targets[0];
        assert_eq!(t.name, "STM32-Debug");
        assert_eq!(t.device, "STM32F103VE");
        assert_eq!(t.defines, "USE_STDPERIPH_DRIVER, STM32F10X_HD");
        assert_eq!(t.includes, r".\Inc;..\Lib\CMSIS");
        assert_eq!(
            t.files,
            vec![
                Entry {
                    group: "Source".into(),
                    path: r".\src\main.c".into(),
                    excluded: false,
                },
                Entry {
                    group: "Source".into(),
                    path: r".\src\startup.s".into(),
                    excluded: true,
                },
                Entry {
                    group: "Lib".into(),
                    path: r".\lib\a.c".into(),
                    excluded: true,
                },
            ]
        );

        let t2 = &targets[1];
        assert_eq!(t2.name, "STM32-Release");
        assert_eq!(t2.device, "STM32F103ZE");
        assert_eq!(t2.defines, "NDEBUG");
        assert_eq!(t2.includes, r".\Inc");
        assert!(t2.files.is_empty());
    }

    #[test]
    fn parses_legacy_uvproj_and_decodes_escaping() {
        let targets = parse(UVPROJ).expect("应能解析 uvproj");
        assert_eq!(targets.len(), 1);
        let t = &targets[0];
        assert_eq!(t.name, "Target & Test");
        assert_eq!(t.device, "STM32F407VG");
        assert_eq!(t.defines, "A&B, C<D");
        assert_eq!(t.includes, r".\Inc & More;..\x");
        assert_eq!(
            t.files,
            vec![Entry {
                group: "App<1>".into(),
                path: r".\src\a&b.c".into(),
                excluded: false,
            }]
        );
    }

    #[test]
    fn keeps_cdata_trims_and_handles_absent_fields() {
        let xml = r#"<Project><Targets><Target>
            <TargetName>  T1  </TargetName>
            <TargetOption><TargetCommonOption><Device>LPC1768</Device></TargetCommonOption>
            <TargetArmAds><Cads><VariousControls>
              <Define><![CDATA[FOO=1, BAR<2]]></Define>
              <IncludePath><![CDATA[.\Inc;.\Extra]]></IncludePath>
            </VariousControls></Cads></TargetArmAds></TargetOption>
            <Groups>
              <Group>
                <GroupName>G1</GroupName>
                <Files>
                  <File><FilePath>.\a.c</FilePath>
                    <FileOption><CommonProperty><IncludeInBuild>1</IncludeInBuild></CommonProperty></FileOption>
                  </File>
                  <File><FilePath>.\b.c</FilePath>
                    <FileOption><CommonProperty><IncludeInBuild>0</IncludeInBuild></CommonProperty></FileOption>
                  </File>
                </Files>
              </Group>
            </Groups>
        </Target></Targets></Project>"#;
        let targets = parse(xml).unwrap();
        assert_eq!(targets.len(), 1);
        let t = &targets[0];
        assert_eq!(t.name, "T1");
        assert_eq!(t.device, "LPC1768");
        assert_eq!(t.defines, "FOO=1, BAR<2");
        assert_eq!(t.includes, r".\Inc;.\Extra");
        assert_eq!(t.files.len(), 2);
        assert!(!t.files[0].excluded);
        assert!(t.files[1].excluded);

        // 无 Groups / 无 Define 时为空。
        let bare = r#"<Project><Targets><Target><TargetName>T</TargetName></Target></Targets></Project>"#;
        let t = &parse(bare).unwrap()[0];
        assert_eq!(t.name, "T");
        assert_eq!(t.device, "");
        assert_eq!(t.defines, "");
        assert_eq!(t.includes, "");
        assert!(t.files.is_empty());
    }

    #[test]
    fn nested_groups_are_flattened_in_order() {
        let xml = r#"<Project><Targets><Target><TargetName>T</TargetName><Groups>
          <Group><GroupName>Outer</GroupName>
            <Files><File><FilePath>.\o.c</FilePath></File></Files>
            <Group><GroupName>Inner</GroupName>
              <Files><File><FilePath>.\i.c</FilePath></File></Files>
            </Group>
          </Group>
        </Groups></Target></Targets></Project>"#;
        let t = &parse(xml).unwrap()[0];
        assert_eq!(t.files.len(), 2);
        assert_eq!(t.files[0].group, "Outer");
        assert_eq!(t.files[0].path, r".\o.c");
        assert_eq!(t.files[1].group, "Outer/Inner");
        assert_eq!(t.files[1].path, r".\i.c");
    }

    #[test]
    fn rejects_doctype_and_entity_declarations() {
        let xml = r#"<?xml version="1.0"?><!DOCTYPE Project SYSTEM "project_projx.dtd"><Project><Targets><Target><TargetName>T</TargetName></Target></Targets></Project>"#;
        let err = parse(xml).unwrap_err();
        assert!(err.contains("DTD"), "{}", err);

        let xml2 = r#"<Project><!ENTITY x "y"><Targets/></Project>"#;
        let err2 = parse(xml2).unwrap_err();
        assert!(err2.contains("DTD"), "{}", err2);
    }

    #[test]
    fn allows_doctype_text_inside_comment() {
        let xml = r#"<Project><!-- <!DOCTYPE x> --><Targets><Target><TargetName>T</TargetName></Target></Targets></Project>"#;
        let targets = parse(xml).unwrap();
        assert_eq!(targets[0].name, "T");
    }

    #[test]
    fn rejects_malformed_and_structural_errors() {
        let mismatched = r#"<Project><Targets><Target><TargetName>T</TargetName></Targets></Project>"#;
        assert!(parse(mismatched).unwrap_err().contains("解析"));

        let unclosed = r#"<Project><Targets><Target><TargetName>T</TargetName>"#;
        assert!(parse(unclosed).unwrap_err().contains("解析"));

        assert!(parse("<Foo/>").unwrap_err().contains("Project"));
        assert!(parse("<Project></Project>").unwrap_err().contains("Targets"));
        assert!(parse("<Project><Targets></Targets></Project>")
            .unwrap_err()
            .contains("Target"));
        assert!(parse("   ").unwrap_err().contains("为空"));

        let trailing = r#"<Project><Targets><Target><TargetName>T</TargetName></Target></Targets></Project> tail"#;
        let err = parse(trailing).unwrap_err();
        assert!(err.contains("多余") || err.contains("解析"), "{}", err);
    }

    #[test]
    fn rejects_excessive_input_size() {
        let big = "x".repeat(MAX_INPUT_BYTES + 1);
        let err = parse(&big).unwrap_err();
        assert!(err.contains("过大"), "{}", err);
    }

    #[test]
    fn rejects_excessive_text_size() {
        let mut xml = String::from("<Project><Targets><Target><TargetName>");
        xml.push_str(&"y".repeat(MAX_TEXT_BYTES + 1));
        xml.push_str("</TargetName></Target></Targets></Project>");
        let err = parse(&xml).unwrap_err();
        assert!(err.contains("文本"), "{}", err);
    }

    #[test]
    fn rejects_excessive_depth() {
        let mut xml = String::from("<Project><Targets><Target><TargetName>T</TargetName>");
        let n = MAX_DEPTH + 5;
        for _ in 0..n {
            xml.push_str("<a>");
        }
        for _ in 0..n {
            xml.push_str("</a>");
        }
        xml.push_str("</Target></Targets></Project>");
        let err = parse(&xml).unwrap_err();
        assert!(err.contains("嵌套"), "{}", err);
    }

    #[test]
    fn rejects_too_many_elements() {
        let mut xml = String::from("<Project><Targets><Target><TargetName>T</TargetName>");
        xml.push_str(&"<a/>".repeat(MAX_ELEMENTS + 10));
        xml.push_str("</Target></Targets></Project>");
        let err = parse(&xml).unwrap_err();
        assert!(err.contains("元素数量"), "{}", err);
    }
}
