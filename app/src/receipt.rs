//! 离线单页中文报告：仅使用 std，不含外部链接与脚本，可打印。

use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default] Unwritten,
    Simulated, Verified, Failed, Stale, Pending, SimFailed,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unwritten => "未写入", Self::Simulated => "模拟成功（未写入实物）",
            Self::Verified => "实物已校验并复位", Self::Failed => "写入失败",
            Self::Stale => "已过期", Self::Pending => "写入中，尚未校验", Self::SimFailed => "模拟失败",
        }
    }
}

pub struct Report {
    pub project: String, pub job: u64, pub elapsed_ms: u128, pub flash: u64, pub ram: u64,
    pub digest: String, pub firmware: String, pub status: Status, pub version: String,
}

impl Report {
    #[cfg(test)]
    pub fn html(&self)->String{self.for_target(&crate::profile::Profile::default())}
    pub fn for_target(&self,cfg:&crate::profile::Profile) -> String {
        let (p, st) = (esc(&self.project), esc(self.status.label()));
        let (dg, fw, ver) = (esc(&self.digest), esc(&self.firmware), esc(&self.version));
        let mut h = String::with_capacity(4096);
        h.push_str(HEAD);
        let _ = write!(h, r#"<header><h1>构建报告 · {p}</h1><p class="sub">任务 #{job} · 离线导出快照</p><span class="badge">{st}</span></header><table><tbody>"#, p = p, job = self.job, st = st);
        let _ = write!(h, r#"<tr><th>项目</th><td>{p}</td></tr><tr><th>任务编号</th><td>#{job}</td></tr><tr><th>下载状态</th><td>{st}</td></tr><tr><th>构建耗时</th><td>{ms} ms</td></tr><tr><th>Flash 占用</th><td>{flash} 字节</td></tr><tr><th>RAM 占用</th><td>{ram} 字节</td></tr><tr><th>SHA-256 BIN 摘要</th><td><code>{dg}</code></td></tr><tr><th>固件文件</th><td><code>{fw}</code></td></tr><tr><th>版本</th><td>{ver}</td></tr><tr><th>目标芯片</th><td>{} / {}</td></tr>"#,cfg.device().name,cfg.probe_name(), p = p, job = self.job, st = st, ms = self.elapsed_ms, flash = self.flash, ram = self.ram, dg = dg, fw = fw, ver = ver);
        let _ = write!(h, r#"</tbody></table><p class="note">以上为任务 #{job} 在本次导出时的快照。模拟仅验证软件流程。实物校验仅表示工具返回校验及复位成功，未测量程序运行效果。</p><footer>离线生成 · 仅使用内嵌样式 · 可打印保存为 PDF</footer></div></body></html>"#, job = self.job);
        h
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

const HEAD: &str = r#"<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>构建报告</title><style>
*{box-sizing:border-box}body{margin:0;padding:24px;font-family:"Microsoft YaHei","PingFang SC",system-ui,sans-serif;background:radial-gradient(circle at 15% 0,#12324a,#08111f 60%);color:#e6f1fb;min-height:100vh}.wrap{max-width:960px;margin:0 auto}header{background:linear-gradient(135deg,#0e7490,#1d4ed8);border-radius:16px;padding:22px 26px;box-shadow:0 12px 30px rgba(2,8,23,.5)}h1{margin:0;font-size:24px}.sub{margin:6px 0 0;color:#d7ecff;font-size:13px}.badge{display:inline-block;margin-top:12px;padding:5px 12px;border-radius:999px;background:#06283d;border:1px solid #22d3ee;color:#a5f3fc;font-size:13px;font-weight:600}table{width:100%;border-collapse:collapse;margin-top:18px;background:rgba(9,24,40,.85);border:1px solid #17405c;border-radius:14px;overflow:hidden;font-size:14px}
th,td{padding:12px 14px;text-align:left;border-bottom:1px solid #12324a;vertical-align:top;word-break:break-word}th{width:32%;color:#7dd3fc;font-weight:600;background:rgba(14,116,144,.18)}tr:last-child th,tr:last-child td{border-bottom:0}code{font-family:Consolas,"Courier New",monospace;font-size:13px;color:#99f6e4;background:#061a2b;padding:2px 6px;border-radius:6px;word-break:break-all}.note{margin-top:14px;padding:12px 14px;border-left:3px solid #22d3ee;background:rgba(8,145,178,.12);border-radius:8px;font-size:13px;color:#cfe9f7;line-height:1.7}footer{margin-top:16px;font-size:12px;color:#7f9db8;text-align:center}
@media(max-width:640px){body{padding:12px}header{padding:18px}h1{font-size:20px}th,td{display:block;width:100%}th{border-bottom:0;padding-bottom:2px}td{padding-top:2px}}@media print{body{background:#fff;color:#111;padding:0}.wrap{max-width:none}header{background:#0e7490;color:#fff;box-shadow:none}table{background:#fff;border-color:#9ca3af}th{background:#e0f2fe;color:#0c4a6e}td,th{border-bottom-color:#cbd5e1}code{background:#f1f5f9;color:#0f766e}.note{background:#f0f9ff;color:#0c4a6e}footer{color:#555}}
</style></head><body><div class="wrap">"#;

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Status; 7] = [Status::Unwritten, Status::Simulated, Status::Verified, Status::Failed, Status::Stale, Status::Pending, Status::SimFailed];

    fn rep(status: Status) -> Report {
        Report {
            project: r#"<script>alert("p")</script>&'"#.into(), job: 7, elapsed_ms: 1234,
            flash: 20480, ram: 3072, digest: "ab<cd>\"&'ef".into(), firmware: "fw/<x>.bin".into(),
            status, version: "v1.0 <b>&".into(),
        }
    }

    #[test]
    fn labels_are_distinct_and_truthful() {
        let mut set = std::collections::HashSet::new();
        for s in ALL { assert!(set.insert(s.label())); }
        assert_eq!(set.len(), 7);
        assert!(Status::Simulated.label().contains("未写入实物") && !Status::Simulated.label().contains("验证"));
        assert!(Status::Verified.label().contains("实物已校验") && Status::Verified.label().contains("复位"));
    }

    #[test]
    fn html_escapes_malicious_values() {
        let h = rep(Status::Failed).html();
        assert!(!h.contains("<script") && !h.contains("http://") && !h.contains("https://") && !h.contains("src="));
        assert!(h.contains("&lt;script&gt;alert(&quot;p&quot;)&lt;/script&gt;&amp;&#39;"));
        assert!(h.contains("&lt;b&gt;&amp;") && h.contains("ab&lt;cd&gt;&quot;&amp;&#39;ef") && h.contains("fw/&lt;x&gt;.bin"));
        assert!(h.contains("STM32F103C8T6") && h.contains("SHA-256 BIN 摘要") && h.contains("任务 #7"));
    }

    #[test]
    fn every_status_renders_snapshot_note() {
        for s in ALL {
            let h = rep(s).html();
            assert!(h.contains(s.label()) && h.contains("本次导出时的快照") && h.contains("离线生成"));
            assert!(h.ends_with("</html>") && !h.contains("<script"));
        }
    }
}
