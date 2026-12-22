use crate::knowledge_base::KbCard;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RubricItem {
    pub must: bool,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpHint {
    pub q: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankQuestion {
    pub id: String,
    pub group: String,
    pub question: String,
    pub probe: String,
    pub keywords: String,
    pub rubric: Vec<RubricItem>,
    pub avoid: Vec<String>,
    pub steps: Vec<String>,
    pub answer: String,
    pub follow_ups: Vec<FollowUpHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockBank {
    #[serde(default)]
    #[allow(dead_code)]
    pub version: u32,
    pub name: String,
    pub job_description: String,
    pub questions: Vec<BankQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeEntry {
    pub id: String,
    pub timestamp_ms: u64,
    pub category: String,
    pub question: String,
    pub user_answer: String,
    pub better_answer: String,
    pub takeaway: String,
    #[serde(default)]
    pub score: Option<i32>,
    #[serde(default)]
    pub must_hit: usize,
    #[serde(default)]
    pub must_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockScore {
    pub total: i32,
    pub items: Vec<String>, // "hit" | "partial" | "miss"
    pub major_error: bool,
    pub must_hit: usize,
    pub must_total: usize,
    pub recommended_next: String, // "retry" | "follow_up" | "next_question"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockSnapshot {
    pub bank: MockBank,
    pub practice_history: Vec<PracticeEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PracticeHistoryDisk {
    #[serde(default)]
    #[allow(dead_code)]
    version: u32,
    entries: Vec<PracticeEntry>,
}

pub struct MockStore {
    pub bank: MockBank,
    pub practice_history: Vec<PracticeEntry>,
}

impl Default for MockStore {
    fn default() -> Self {
        Self {
            bank: build_default_qa_bank(),
            practice_history: Vec::new(),
        }
    }
}

fn config_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("failed resolving config dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed creating config dir: {e}"))?;
    Ok(dir.join(name))
}

fn write_json_atomic<T: Serialize>(path: &std::path::Path, value: &T) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    let serialized =
        serde_json::to_string_pretty(value).map_err(|e| format!("json serialize error: {e}"))?;
    fs::write(&tmp, serialized).map_err(|e| format!("temp write error: {e}"))?;
    fs::rename(&tmp, path).or_else(|_| {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| format!("atomic rename error: {e}"))
    })
}

impl MockStore {
    pub fn load_or_seed(app: &AppHandle) -> Self {
        let bank = match config_file(app, "mock_bank.json") {
            Ok(path) if path.exists() => fs::read_to_string(&path)
                .ok()
                .and_then(|raw| serde_json::from_str::<MockBank>(&raw).ok())
                .filter(|b| !b.questions.is_empty())
                .unwrap_or_else(build_default_qa_bank),
            Ok(path) => {
                let seeded = build_default_qa_bank();
                let _ = write_json_atomic(&path, &seeded);
                seeded
            }
            Err(_) => build_default_qa_bank(),
        };

        let practice_history = config_file(app, "practice_history.json")
            .ok()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|raw| serde_json::from_str::<PracticeHistoryDisk>(&raw).ok())
            .map(|d| d.entries)
            .unwrap_or_default();

        Self {
            bank,
            practice_history,
        }
    }

    pub fn snapshot(&self) -> MockSnapshot {
        MockSnapshot {
            bank: self.bank.clone(),
            practice_history: self.practice_history.clone(),
        }
    }

    pub fn save_practice(
        &mut self,
        app: &AppHandle,
        mut entry: PracticeEntry,
    ) -> Result<MockSnapshot, String> {
        entry.question = entry.question.trim().to_string();
        entry.better_answer = entry.better_answer.trim().to_string();
        entry.takeaway = entry.takeaway.trim().to_string();
        if entry.question.is_empty() || entry.better_answer.is_empty() {
            return Err("题目与沉淀回答不能为空".to_string());
        }
        if entry.id.trim().is_empty() {
            let ts = now_ms();
            entry.id = format!("prac_{ts}_{}", self.practice_history.len() + 1);
            if entry.timestamp_ms == 0 {
                entry.timestamp_ms = ts;
            }
        }
        if let Some(existing) = self
            .practice_history
            .iter_mut()
            .find(|e| e.id == entry.id || e.question == entry.question)
        {
            *existing = entry;
        } else {
            self.practice_history.insert(0, entry);
        }
        if self.practice_history.len() > 80 {
            self.practice_history.truncate(80);
        }
        let path = config_file(app, "practice_history.json")?;
        write_json_atomic(
            &path,
            &PracticeHistoryDisk {
                version: 1,
                entries: self.practice_history.clone(),
            },
        )?;
        Ok(self.snapshot())
    }

    pub fn delete_practice(&mut self, app: &AppHandle, id: &str) -> Result<MockSnapshot, String> {
        let prev = self.practice_history.len();
        self.practice_history.retain(|e| e.id != id);
        if self.practice_history.len() != prev {
            let path = config_file(app, "practice_history.json")?;
            write_json_atomic(
                &path,
                &PracticeHistoryDisk {
                    version: 1,
                    entries: self.practice_history.clone(),
                },
            )?;
        }
        Ok(self.snapshot())
    }
}

pub fn bank_to_reference_cards(bank: &MockBank) -> Vec<KbCard> {
    bank.questions
        .iter()
        .map(|q| {
            let cue = if !q.steps.is_empty() {
                q.steps.join(" → ")
            } else {
                q.probe.clone()
            };
            let mut detail = format!("【示范口述】{}\n", q.answer);
            if !q.avoid.is_empty() {
                detail.push_str("【避坑/禁说】");
                detail.push_str(&q.avoid.join("；"));
                detail.push('\n');
            }
            KbCard {
                id: format!("bank_{}", q.id),
                category: format!("题库·{}", q.group),
                title: q.question.clone(),
                keywords: q.keywords.clone(),
                quick_cue: cue,
                detail,
            }
        })
        .collect()
}

pub fn practice_to_reference_cards(entries: &[PracticeEntry]) -> Vec<KbCard> {
    entries
        .iter()
        .filter(|e| !e.question.trim().is_empty() && !e.better_answer.trim().is_empty())
        .map(|e| {
            let cue = if !e.takeaway.trim().is_empty() {
                e.takeaway.clone()
            } else {
                e.better_answer.chars().take(72).collect()
            };
            let score_note = e
                .score
                .map(|s| format!("（练题评分 {s} 分）"))
                .unwrap_or_default();
            KbCard {
                id: format!("prac_{}", e.id),
                category: format!("练题沉淀·{}", e.category),
                title: e.question.clone(),
                keywords: e.question.clone(),
                quick_cue: format!("{score_note}{cue}"),
                detail: format!(
                    "【候选人考前已打磨的个人高分口述】{}\n【改进备忘】{}",
                    e.better_answer, e.takeaway
                ),
            }
        })
        .collect()
}

fn sanitize_tag_input(s: &str) -> String {
    s.replace('<', "＜").replace('>', "＞").trim().to_string()
}

/// Builds a cache-friendly static System Prompt and structured User Prompt for grading a mock answer.
pub fn build_grade_prompts(
    question: &str,
    rubric: &[RubricItem],
    avoid: &[String],
    reference_answer: &str,
    user_answer: &str,
    spoken_seconds: u32,
    profile_context: Option<&str>,
) -> (String, String) {
    let mut system = String::from(
        "你是大厂资深软件测试 / 测试开发面试官兼私教。你的任务是严格但建设性地批改候选人的模拟面试口述回答。\n\
         输出必须严格分为两部分：\n\
         第一部分：在最开头输出一行标准 JSON 标签（不要加代码块围栏）：\n\
         <verdict>{\"score\": 0到100整数, \"items\": [\"hit\"|\"partial\"|\"miss\", ...], \"majorError\": true或false}</verdict>\n\
         其中 items 数组长度必须与评分细则条数完全一致（逐条对应：hit=讲到位，partial=提到但太浅或不够准，miss=完全遗漏）。\n\
         第二部分：紧接着用简洁、直白、零 AI 腔的中文输出三个小节：\n\
         ### 逐项复盘\n\
         逐条点评必答/加分项命中情况，若踩中【避坑红线】直接一针见血指出。\n\
         ### 一句话改进建议\n\
         用 1~2 句（≤60字）总结最值钱的提分抓手，方便考前快速扫一眼。\n\
         ### 升级版口述示范\n\
         在保留候选人已有亮点的基础上，补齐漏点改写成 180~280 字自然真人口述（可直接照念，禁用书面套话、不加代码块，除非明确手撕代码题）。",
    );
    if let Some(ctx) = profile_context.filter(|c| !c.trim().is_empty()) {
        system.push_str("\n\n## 候选人真实背景\n");
        system.push_str(ctx.trim());
    }

    let char_count = user_answer.chars().count();
    let pace_line = if spoken_seconds >= 5 {
        let cpm = (char_count as u64 * 60) / u64::from(spoken_seconds);
        format!("作答方式：语音口述，约 {char_count} 字 / {spoken_seconds} 秒（语速约 {cpm} 字/分钟）")
    } else {
        format!("作答方式：文字/快速口述，约 {char_count} 字")
    };

    let mut rubric_block = String::new();
    for (idx, item) in rubric.iter().enumerate() {
        let tag = if item.must { "必答" } else { "加分" };
        rubric_block.push_str(&format!("{}. [{}] {}\n", idx + 1, tag, item.text));
    }

    let avoid_block = if avoid.is_empty() {
        "无特殊红线，注意不要泛泛背定义或编造未做过的经历。".to_string()
    } else {
        avoid
            .iter()
            .map(|a| format!("- {a}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let user = format!(
        "<question>\n{}\n</question>\n\n\
         <rubric>\n{}</rubric>\n\n\
         <avoid_redlines>\n{}\n</avoid_redlines>\n\n\
         <reference_answer>\n{}\n</reference_answer>\n\n\
         <candidate_answer>\n{}\n</candidate_answer>\n\n\
         {}\n\n请严格按要求先输出 <verdict> JSON，再输出三节复盘与升级版口述示范。",
        sanitize_tag_input(question),
        rubric_block,
        avoid_block,
        sanitize_tag_input(reference_answer),
        sanitize_tag_input(user_answer),
        pace_line
    );

    (system, user)
}

/// Builds prompts for generating one sharp realistic follow-up question probing the candidate's answer.
pub fn build_followup_prompts(
    question: &str,
    user_answer: &str,
    hints: &[FollowUpHint],
    pressure: bool,
    profile_context: Option<&str>,
) -> (String, String) {
    let mut system = String::from(
        "你是大厂资深软件测试 / 测试开发面试官，正在进行真人模拟面试追问。\n\
         请紧扣候选人刚才回答里最薄弱、最泛泛或最值得深挖的一个点，只提出【1 个】口语化追问问题（25~65字），\n\
         绝不重复原题，不要加寒暄、不要给答案、不要列多道题。",
    );
    if let Some(ctx) = profile_context.filter(|c| !c.trim().is_empty()) {
        system.push_str("\n\n## 候选人真实背景\n");
        system.push_str(ctx.trim());
    }

    let hint_lines = if hints.is_empty() {
        String::new()
    } else {
        let list = hints
            .iter()
            .map(|h| format!("- {}（考察：{}）", h.q, h.hint))
            .collect::<Vec<_>>()
            .join("\n");
        format!("\n\n<recommended_followup_angles>\n{list}\n</recommended_followup_angles>")
    };

    let tone = if pressure {
        "【压力面试风格】请提出一道犀利、直击生产边界或反例的深挖追问，核验候选人是真做过还是背八股。"
    } else {
        "【标准面试风格】请顺着候选人的回答自然再往下深挖一层（如具体排查动作、边界异常或落地细节）。"
    };

    let user = format!(
        "<original_question>\n{}\n</original_question>\n\n\
         <candidate_answer>\n{}\n</candidate_answer>{}\n\n{}\n直接输出这一句追问即可：",
        sanitize_tag_input(question),
        sanitize_tag_input(user_answer),
        hint_lines,
        tone
    );

    (system, user)
}

#[derive(Deserialize)]
struct RawVerdict {
    score: Option<i32>,
    items: Option<Vec<String>>,
    #[serde(rename = "majorError", default)]
    major_error: bool,
}

pub fn parse_verdict(
    raw: &str,
    rubric: &[RubricItem],
    follow_up_depth: u8,
    attempts: u8,
) -> Option<MockScore> {
    let start_tag = "<verdict>";
    let end_tag = "</verdict>";
    let b = raw.find(start_tag)? + start_tag.len();
    let e = raw[b..].find(end_tag)? + b;
    let body = raw[b..e].trim();
    let parsed: RawVerdict = serde_json::from_str(body).ok()?;
    let total = parsed.score?.clamp(0, 100);

    let mut normalized_items: Vec<String> = parsed
        .items
        .unwrap_or_default()
        .into_iter()
        .map(|s| match s.trim().to_lowercase().as_str() {
            "hit" => "hit".to_string(),
            "partial" => "partial".to_string(),
            _ => "miss".to_string(),
        })
        .collect();
    while normalized_items.len() < rubric.len() {
        normalized_items.push("miss".to_string());
    }
    normalized_items.truncate(rubric.len());

    let mut must_total = 0usize;
    let mut must_hit = 0usize;
    for (idx, item) in rubric.iter().enumerate() {
        if item.must {
            must_total += 1;
            if normalized_items.get(idx).map(String::as_str) == Some("hit") {
                must_hit += 1;
            }
        }
    }

    let recommended_next = if (total < 70 || parsed.major_error || must_hit < must_total) && attempts < 2
    {
        "retry"
    } else if follow_up_depth < 1 && total >= 65 {
        "follow_up"
    } else {
        "next_question"
    };

    Some(MockScore {
        total,
        items: normalized_items,
        major_error: parsed.major_error,
        must_hit,
        must_total,
        recommended_next: recommended_next.to_string(),
    })
}

pub fn strip_verdict(raw: &str) -> String {
    let start_tag = "<verdict>";
    let end_tag = "</verdict>";
    if let Some(b) = raw.find(start_tag) {
        if let Some(rel_e) = raw[b + start_tag.len()..].find(end_tag) {
            let after = b + start_tag.len() + rel_e + end_tag.len();
            let mut out = String::with_capacity(raw.len());
            out.push_str(&raw[..b]);
            out.push_str(&raw[after..]);
            return out.trim().to_string();
        }
        return raw[..b].trim().to_string();
    }
    raw.trim().to_string()
}

pub fn extract_md_section(md: &str, heading_contains: &str) -> String {
    let mut capturing = false;
    let mut out = String::new();
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("## ") || trimmed.starts_with("### ") {
            if capturing {
                break;
            }
            if trimmed.contains(heading_contains) {
                capturing = true;
            }
            continue;
        }
        if capturing {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn must(text: &str) -> RubricItem {
    RubricItem {
        must: true,
        text: text.to_string(),
    }
}

fn bonus(text: &str) -> RubricItem {
    RubricItem {
        must: false,
        text: text.to_string(),
    }
}

fn fu(q: &str, hint: &str) -> FollowUpHint {
    FollowUpHint {
        q: q.to_string(),
        hint: hint.to_string(),
    }
}

pub fn build_default_qa_bank() -> MockBank {
    MockBank {
        version: 1,
        name: "软件测试 / 测试开发高频真题库".to_string(),
        job_description: "软件测试工程师 / 测试开发工程师：负责功能与接口测试、测试用例设计、Python/Java 自动化测试框架维护、性能压测与线上质量保障。".to_string(),
        questions: vec![
            BankQuestion {
                id: "qa_m01".into(),
                group: "开场与项目".into(),
                question: "请用一分钟介绍一下你自己，重点说和软件测试岗位最相关的经历和优势。".into(),
                probe: "能否在 60 秒内精准对齐岗位要求，而不是流水账背简历。".into(),
                keywords: "自我介绍,一分钟介绍,介绍自己,优势,背景介绍".into(),
                rubric: vec![
                    must("交代核心背景与求职定位（软件测试/测开）"),
                    must("说出具体掌握的测试技能栈（测试设计、抓包、Python/Java、接口自动化/SQL）"),
                    must("举一个最具代表性的项目或实操成果"),
                    bonus("表达对质量保障或测试效率提升的思考"),
                ],
                avoid: vec![
                    "从出生/高中开始念流水账超过 2 分钟".into(),
                    "只喊口号说“我细心负责”，没有任何具体工具或项目支撑".into(),
                ],
                steps: vec!["一句话定位".into(), "技术栈与测试能力".into(), "代表项目与产出".into(), "岗位匹配收尾".into()],
                answer: "面试官您好，我求职的方向是软件测试工程师，核心优势是扎实的测试基础加上 Python 和 Java 双语言工程能力。平时主要围绕功能用例设计、抓包排障、接口与 UI 自动化以及 SQL 数据校验来保障版本质量。项目里我用 Pytest 搭过数据驱动的接口自动化回归集，也能熟练用 Fiddler、JMeter 和 Linux 日志快速定界前后端与性能问题。我希望加入团队后既能把基础测试守稳，也能通过自动化和工具把回归效率提起来。".into(),
                follow_ups: vec![
                    fu("你刚才提到用 Python 做过自动化，具体解决了什么手工测试的痛点？", "落到回归耗时、数据准备或频繁发版场景"),
                ],
            },
            BankQuestion {
                id: "qa_m02".into(),
                group: "开场与项目".into(),
                question: "挑一个你最熟悉的项目，讲讲你在里面负责哪些测试工作，遇到过最棘手的一个 Bug 是什么？".into(),
                probe: "核验项目真实参与度与深度排查能力（STAR 结构）。".into(),
                keywords: "项目介绍,负责什么,最难的bug,棘手,项目深挖,测试工作".into(),
                rubric: vec![
                    must("简明交代项目业务背景与自己具体负责的测试模块"),
                    must("用具体现象说明最棘手的 Bug 及排查定位过程（抓包/日志/查库）"),
                    must("说明最终根因、修复验证及后续防复发沉淀"),
                    bonus("带出测试数据隔离、并发或环境差异等工程细节"),
                ],
                avoid: vec![
                    "说“没遇到什么难题，都是普通 UI 样式 Bug”".into(),
                    "把整个团队的功能都说成自己一个人测完且开发完".into(),
                ],
                steps: vec!["一句话项目背景".into(), "个人测试职责".into(), "棘手 Bug 现场与排查链".into(), "根因与防复发沉淀".into()],
                answer: "我重点负责的是交易下单和优惠券核销模块的测试，覆盖需求评审、接口与功能测试以及核心回归自动化。最棘手的一次是测试环境偶现重复扣券，前端看起来已经置灰防连点了。我抓包拿到 TraceId 查后端日志和数据库流水，发现弱网超时重试加多端同时点击时，接口没按券 ID 做幂等锁，两个请求同时读到券未使用就都扣成功了。后来我用 JMeter 并发脚本把偶现变成必现，推动开发加了数据库唯一约束和分布式锁，同时把这个并发校验固化进了自动化回归里。".into(),
                follow_ups: vec![
                    fu("如果当时开发说“线上概率极低不用改”，你会怎么说服他？", "用资损影响、可复现并发脚本和低成本修复方案推动"),
                ],
            },
            BankQuestion {
                id: "qa_m03".into(),
                group: "测试基础与用例".into(),
                question: "给你一个「优惠券下单支付」功能，你会从哪些维度设计测试用例？".into(),
                probe: "考察体系化测试思维：能否从功能延伸到异常边界、接口绕过、并发幂等和数据一致性。".into(),
                keywords: "优惠券,下单,支付,怎么测,测试用例,场景设计,并发".into(),
                rubric: vec![
                    must("覆盖核心功能与规则（满减门槛、有效期、叠加限制、取消/退款退券）"),
                    must("覆盖异常与边界（弱网断网、卡过期临界秒、金额精度/0元单）"),
                    must("覆盖并发与幂等（多端同用一张券防超用、防重复扣款）"),
                    must("覆盖安全与数据一致性（抓包绕过前端传他人券 ID 越权、订单/券/支付三表对账）"),
                    bonus("补充性能压测或兼容性测试点"),
                ],
                avoid: vec![
                    "只讲页面按钮点一点、金额对不对，完全不提接口越权和并发幂等".into(),
                ],
                steps: vec!["先保主流程规则".into(), "异常与边界临界值".into(), "接口安全与越权".into(), "并发幂等与三方对账".into()],
                answer: "测这类涉资交易功能，我会按先保主流程、再抠异常边界、最后盯并发和一致性的顺序来拆。首先是业务规则，用等价类和边界值验证满减门槛、有效期、不可叠加限制和金额精度，以及取消订单、部分退款后优惠券能不能准确退回。其次是异常和安全边界，重点测弱网重试会不会重复扣款、卡在券过期那一秒提交怎么处理，还会抓包绕过前端校验，拿别人的券 ID 直调接口看后端能不能拦住越权。最后用 JMeter 模拟多端同时抢用同一张券测并发幂等，并核对订单表、券状态表和支付流水三方数据一致。".into(),
                follow_ups: vec![
                    fu("如果支付回调通知因为网络延迟发了两次，你要怎么测这个回调接口？", "用抓包/脚本重放同一笔回调报文，验证状态机与幂等防重复入账"),
                ],
            },
            BankQuestion {
                id: "qa_m04".into(),
                group: "测试基础与用例".into(),
                question: "黑盒测试用例设计方法有哪些？实际工作里你会怎么组合使用？".into(),
                probe: "区分背书派与实战派：知道每种方法的适用场景和组合策略。".into(),
                keywords: "等价类,边界值,判定表,因果图,场景法,正交法,状态迁移,黑盒".into(),
                rubric: vec![
                    must("准确说出核心方法（等价类、边界值、判定表/因果图、场景法、正交法、错误推测）"),
                    must("结合具体业务场景说明何时用哪种（单输入 vs 多条件组合 vs 业务流）"),
                    bonus("说出边界值的上点/离点/内点，或正交法压缩多因子组合数"),
                ],
                avoid: vec![
                    "只报 6 个名词菜名，完全不结合实际输入或业务场景解释".into(),
                ],
                steps: vec!["结论：按场景组合用".into(), "单字段用等价类+边界值".into(), "多条件用判定表/正交法".into(), "全流程用场景法+错误推测".into()],
                answer: "实际项目里不会机械套某一种方法，而是按输入和业务复杂度组合用。单字段校验比如金额、手机号和密码长度，直接用等价类划分加边界值分析，重点卡死上点、离点、内点和空值特殊字符。遇到满减券加会员等级加库存这种多条件强耦合规则，用判定表防止漏掉组合；如果条件因子太多组合爆炸，就用正交实验法压缩用例数保两两覆盖。整条下单支付流程用场景法和状态迁移图串通主干流与异常流，最后再靠错误推测法补上并发连点和弱网超时这类常见坑。".into(),
                follow_ups: vec![
                    fu("如果一个输入框要求 1 到 100 的整数，你具体挑哪几个边界值测？", "0、1、2、99、100、101 再加空值、小数、负数、非数字"),
                ],
            },
            BankQuestion {
                id: "qa_m05".into(),
                group: "测试基础与用例".into(),
                question: "测试时遇到一个很难复现的偶现 Bug，你会怎么排查和推动解决？".into(),
                probe: "考察工程严谨性、留存现场意识和定位能力。".into(),
                keywords: "偶现,无法复现,复现,定位,日志,抓包,现场".into(),
                rubric: vec![
                    must("第一时间保留完整现场（录屏、后端 TraceId 日志、抓包 HAR、账号与时间点）"),
                    must("用控制变量法拆解可能诱因（缓存、脏数据、弱网、异步竞态/并发、特定环境）"),
                    must("尝试用脚本循环或并发把偶现变必现"),
                    must("即使暂时复现不了，也带齐日志证据提低频 Bug 跟开发共查源码，绝不轻易忽略"),
                ],
                avoid: vec![
                    "说“复现不了我就不管了”或“只让开发自己看”".into(),
                ],
                steps: vec!["先保现场不丢证据".into(), "控变量定位诱因".into(), "脚本循环/并发放大复现".into(), "带证据提单共查代码".into()],
                answer: "遇到偶现 Bug 我绝对不会轻易放过，第一步是第一时间保留现场，把录屏、操作时间、测试账号、抓包报文和对应 TraceId 的服务端日志全存下来，防止环境刷新把证据冲掉。第二步做控制变量排查，重点怀疑是不是缓存过期瞬间、异步回调顺序错乱、特定脏数据或者弱网超时导致的。第三步如果怀疑是竞态或概率触发，我会写个 Python 循环脚本或者用 JMeter 并发跑几十次，尽量把偶现放大成必现。哪怕最后暂时复现不了，也会把完整日志和怀疑点写进缺陷单里，拉着开发一起对照代码逻辑排查风险。".into(),
                follow_ups: vec![
                    fu("如果测试环境复现不了，只有预发或线上偶现，你先排查什么差异？", "配置开关、数据量级、多节点集群/缓存一致性、网关超时时间"),
                ],
            },
            BankQuestion {
                id: "qa_m06".into(),
                group: "测试基础与用例".into(),
                question: "如果版本上线后发生了严重线上漏测故障，你的处理流程和复盘思路是什么？".into(),
                probe: "考察危机响应优先级、复盘格局（查流程不甩锅）和质量左移右移意识。".into(),
                keywords: "漏测,线上故障,线上bug,复盘,测试左移,测试右移,回滚".into(),
                rubric: vec![
                    must("第一优先级是配合止血（回滚/切流/降级）并保留故障现场日志数据"),
                    must("客观复盘漏测根因（需求歧义、用例遗漏、环境/数据差异、发版前私改代码未回归）"),
                    must("给出可落地的防复发措施（补进自动化回归、测试左移准入、测试右移灰度巡检告警）"),
                ],
                avoid: vec![
                    "一上来先甩锅给开发或产品，或者只说“下次我会更细心”这种空话".into(),
                ],
                steps: vec!["先止血留现场".into(), "5-Why 查漏测环节".into(), "机制落地（左移+右移+自动化固化）".into()],
                answer: "线上出故障第一反应一定是先配合止血，协助开发评估回滚、切流或者功能降级，同时把报错日志、请求报文和异常数据快照留下来，别一重启把现场清没了。业务恢复后再做对事不对人的复盘，搞清楚到底漏在哪个环节：是需求评审隐性约束没对齐、用例漏了极端边界、测试和生产环境配置数据不一致，还是上线前临时改代码漏了回归。最后一定要落到机制上，而不是口头说下次细心——把这次场景直接固化进自动化回归集，往前抓需求评审和提测冒烟门禁，往后补灰度验证和核心接口定时巡检告警。".into(),
                follow_ups: vec![
                    fu("怎么区分一个线上故障是「测试漏测」还是「环境不可控」？", "看测试阶段是否本可通过用例、配置比对或流量回放覆盖"),
                ],
            },
            BankQuestion {
                id: "qa_m07".into(),
                group: "测试基础与用例".into(),
                question: "你提了一个 Bug，但开发说「这不是 Bug / 需求就是这样 / 我本地好好的」，你怎么办？".into(),
                probe: "考察跨角色沟通情商、拿证据说话和风险决策意识。".into(),
                keywords: "开发不认,扯皮,拒绝修复,不是bug,本地好好的,沟通".into(),
                rubric: vec![
                    must("先自查环境、分支版本和测试数据，确保证据扎实（PRD/抓包/日志）"),
                    must("站在用户影响与业务风险角度沟通，不对人只对事"),
                    must("需求模糊时拉产品经理三方确认并补齐文档"),
                    bonus("若临近发版且风险可控，经评审共识可记单延期下个版本闭环"),
                ],
                avoid: vec![
                    "直接和开发吵架，或者怕得罪开发直接默默把 Bug 关掉".into(),
                ],
                steps: vec!["先自查再举证".into(), "对齐用户风险".into(), "模糊需求拉产品拍板".into(), "按发版风险评估排期".into()],
                answer: "遇到这种情况我不会情绪化争辩，先做一步自查，确认自己连的环境、代码分支和测试数据都没问题，避免乌龙；如果开发说本地好好的，就比对两边环境配置、数据和缓存差异，带上抓包报文、报错日志和复现步骤直接现场复现给他看。如果是需求理解分歧，就对照 PRD 原文从用户影响和线上风险去聊，PRD 没写清的地方直接拉产品经理三方对齐并补文档。万一确实临近上线改动风险大、影响面又极小，经项目组确认可以延后到下个版本，但工单必须保留跟踪直到真正闭环。".into(),
                follow_ups: vec![
                    fu("如果产品和开发都说先带病上线，但你评估会导致资损，你怎么做？", "书面同步风险评估与影响范围给测试负责人/项目经理，留痕不私下妥协"),
                ],
            },
            BankQuestion {
                id: "qa_m08".into(),
                group: "接口与网络".into(),
                question: "测试中发现页面报错或数据显示不对，你怎么快速判断是前端还是后端的 Bug？".into(),
                probe: "软件测试必考基础实操题，检验抓包与链路定位能力。".into(),
                keywords: "前后端定位,前端还是后端,抓包,fiddler,charles,f12,network".into(),
                rubric: vec![
                    must("通过浏览器 F12 Network 或 Charles/Fiddler 抓包定界"),
                    must("检查请求侧（是否发请求、URL/Header/参数格式是否正确）判断前端问题"),
                    must("检查响应侧（HTTP 状态码、业务码、返回 JSON 数据与落库）判断后端问题"),
                    must("响应正确但页面展示错位/白屏/控制台报错则归前端渲染"),
                    bonus("提及附带 TraceId 查服务端日志和数据库核对"),
                ],
                avoid: vec![
                    "只说“看界面报错提示”而不提抓包看请求响应报文".into(),
                ],
                steps: vec!["抓包工具定界".into(), "查 Request 请求".into(), "查 Response 与日志落库".into(), "核对前端渲染".into()],
                answer: "我一般直接通过抓包看请求和响应，两分钟就能把前后端定清楚。Web 端开 F12 Network、移动端用 Charles 或 Fiddler：第一先看请求有没有发出去、URL、Header 和入参字段对不对，如果点了按钮没发请求，或者入参漏传、格式拼错，基本就是前端问题；第二看响应状态码和 JSON 数据，如果入参完全符合文档但后端返回 500、报错或者金额状态算错，那就是后端逻辑或数据库的问题，我会顺手拿 TraceId 查后端日志和库表确认；第三如果接口返回的 JSON 完全正确，但页面白屏、字段错位或控制台报 JS 错，那就是前端解析渲染问题。".into(),
                follow_ups: vec![
                    fu("移动端抓不到 HTTPS 明文包，通常是什么原因？", "未安装信任 Charles 证书、Android 7+ 网络安全配置限制或开启了 SSL Pinning"),
                ],
            },
            BankQuestion {
                id: "qa_m09".into(),
                group: "接口与网络".into(),
                question: "HTTP 状态码里 401 和 403、502 和 504 分别有什么区别？GET 和 POST 本质区别是什么？".into(),
                probe: "检验网络协议基本功是否扎实准确，避免背错伪概念。".into(),
                keywords: "http,状态码,401,403,502,504,get,post,幂等".into(),
                rubric: vec![
                    must("准确区分 401（未认证/Token 缺失或过期）与 403（已认证但无权限）"),
                    must("准确区分 502（网关收到上游无效响应/上游挂了）与 504（网关等上游超时）"),
                    must("说明 GET 与 POST 的语义、参数位置、幂等与缓存差异"),
                    bonus("点明 POST 并不比 GET 更安全（抓包都明文可见），真正加密靠 HTTPS"),
                ],
                avoid: vec![
                    "错误地说“POST 是加密传输的所以安全”或“HTTP 协议规定 GET 参数只能 2KB”".into(),
                ],
                steps: vec!["401 vs 403".into(), "502 vs 504".into(), "GET vs POST 语义与幂等".into(), "安全性破除误区".into()],
                answer: "401 和 403 核心是认证和授权的区别：401 是没登录或者 Token 过期无效，服务端不知道你是谁；403 是服务端认出你是谁了，但你没权限访问这个资源。502 和 504 都出在网关层：502 是上游服务挂了或返回了非法响应，网关拿不到有效结果；504 是上游处理太慢，网关等超时了。至于 GET 和 POST，本质都是基于 TCP 的 HTTP 请求，区别在语义和约定：GET 语义是查询、应该是幂等的且可缓存，参数放 URL；POST 语义是提交变更、非幂等，参数放 Body 更适合大数据。另外很多人误以为 POST 更安全，其实抓包都能看到明文，真正防窃听还是要靠 HTTPS。".into(),
                follow_ups: vec![
                    fu("接口测试时如果遇到 504，你会从哪几个方向排查？", "查 Nginx 超时配置、后端慢 SQL/外部依赖超时或线程阻塞"),
                ],
            },
            BankQuestion {
                id: "qa_m10".into(),
                group: "接口与网络".into(),
                question: "Cookie、Session、Token 和 JWT 有什么区别？测鉴权接口时你重点测哪些安全点？".into(),
                probe: "考察认证授权底层原理 + 测试安全敏感度。".into(),
                keywords: "cookie,session,token,jwt,鉴权,越权,安全测试".into(),
                rubric: vec![
                    must("讲清 Cookie（浏览器存储自动携带）与 Session（服务端存状态，靠 sessionId 关联）"),
                    must("讲清 Token/JWT（无状态自包含、签名防篡改但默认明文编码不加密）"),
                    must("列出至少 3 个鉴权安全测试点（过期/篡改、水平越权、垂直越权、登出失效）"),
                    bonus("提到 Cookie 的 HttpOnly/Secure/SameSite 属性或 JWT 主动踢下线黑名单"),
                ],
                avoid: vec![
                    "说 JWT 的 Payload 是加密的可以放密码".into(),
                ],
                steps: vec!["Cookie 与 Session".into(), "Token / JWT 优缺点".into(), "鉴权安全测试点".into()],
                answer: "Cookie 是浏览器存的小数据，发同域请求会自动带上；Session 把登录态存在服务端内存或 Redis 里，通过 Cookie 里的 sessionId 对应，好处是随时能踢下线，缺点是集群需要共享存储。JWT 是无状态 Token，把用户信息和过期时间放在 Payload 里再靠服务端密钥签名防篡改，适合微服务和移动端，但注意 Payload 只是 Base64 编码不是加密，不能放敏感密码，而且签发后提前失效通常要配合黑名单或短有效期加刷新令牌。做接口安全测试时，我必测无 Token 和过期 Token 返 401、篡改 Payload 验签失败、退出登录后旧 Token 不能复用，还会用 A 账号的 Token 改参数查 B 账号数据测水平越权、普通用户调管理接口测垂直越权。".into(),
                follow_ups: vec![
                    fu("如果开发把用户的 JWT 存在前端 localStorage 里，有什么安全风险？", "容易被 XSS 注入脚本直接读取窃取，HttpOnly Cookie 相对更能防 XSS 偷取"),
                ],
            },
            BankQuestion {
                id: "qa_m11".into(),
                group: "Python 与自动化".into(),
                question: "Python 里的深拷贝和浅拷贝有什么区别？你在写测试脚本时踩过相关坑吗？".into(),
                probe: "检验 Python 内存引用理解 + 能否结合测试自动化场景举真实例子。".into(),
                keywords: "深拷贝,浅拷贝,deepcopy,copy,可变对象,python".into(),
                rubric: vec![
                    must("讲清直接赋值、浅拷贝（只拷外层容器，嵌套对象共享引用）与深拷贝（递归全复制）区别"),
                    must("能联系 Python 可变对象（list/dict）与不可变对象说明影响"),
                    must("结合测试数据模板/接口参数化说明用例数据污染场景"),
                ],
                avoid: vec![
                    "混淆赋值和浅拷贝，或举不出任何实际编程/测试场景".into(),
                ],
                steps: vec!["一句话核心差异".into(), "赋值/浅拷贝/深拷贝对比".into(), "测试自动化真实踩坑场景".into()],
                answer: "最核心的区别就是遇到嵌套可变对象时，里层数据到底是共用同一份内存引用，还是彻底复制一份独立的。直接赋值只是多起了一个别名；浅拷贝像 copy.copy 或者切片只复制最外层容器，里面的嵌套列表或字典还指向同一个地址，改里层原对象也会跟着变；深拷贝 copy.deepcopy 会递归把所有层级都重新拷贝一遍，两边彻底隔离。写 Python 接口自动化时特别容易踩这个坑，我们常在公共模块放一份标准请求体字典，如果多条用例只用浅拷贝去改里面的嵌套参数，上一条用例就会把下一条用例的数据污染掉，所以我造测试 payload 时都会统一用 deepcopy。".into(),
                follow_ups: vec![
                    fu("Python 的 list、tuple、dict、set 分别哪些可变哪些不可变，为什么 list 不能当 dict 的 key？", "dict 靠哈希值定位，可变对象修改后哈希会变所以不可哈希"),
                ],
            },
            BankQuestion {
                id: "qa_m12".into(),
                group: "Python 与自动化".into(),
                question: "讲讲 Python 的装饰器、生成器（yield）以及 GIL 全局解释器锁，并发怎么选？".into(),
                probe: "检验 Python 进阶底层与实际并发选型能力。".into(),
                keywords: "装饰器,生成器,yield,gil,多线程,多进程,协程,python".into(),
                rubric: vec![
                    must("讲清装饰器本质（闭包包装函数）及测试常用场景（日志/重试/耗时统计）"),
                    must("讲清生成器（yield 惰性按需生成、极大省内存）"),
                    must("讲清 GIL 机制（同一进程多线程不能并行占多核 CPU，但 IO 阻塞会释放 GIL）"),
                    must("准确给出并发选型：IO 密集用多线程/asyncio，CPU 密集用多进程"),
                ],
                avoid: vec![
                    "说“有 GIL 所以 Python 多线程完全没用”".into(),
                ],
                steps: vec!["装饰器与测试用途".into(), "生成器省内存场景".into(), "GIL 与 IO/CPU 并发选型".into()],
                answer: "装饰器本质上是接收函数并返回新函数的闭包，配合 functools.wraps 保留原函数元信息，我在测试框架里常用它做接口耗时统计、失败自动重试和统一日志记录。生成器用 yield 按需惰性吐出数据，比如读取几百兆服务器日志或者超大 CSV 测试数据时，不用一次加载进内存，内存占用极低。GIL 是 CPython 保护对象引用计数的全局互斥锁，它确实让同一进程里的多线程没法同时跑满多核 CPU，但不是说多线程没用——只要遇到网络请求、磁盘读写这类 IO 阻塞，线程就会主动释放 GIL。所以批量调接口这种 IO 密集型任务用多线程或 asyncio 提速很明显，而大批量加解密、图像处理这类 CPU 密集任务才要切 multiprocessing 多进程。".into(),
                follow_ups: vec![
                    fu("写一个带参数的失败重试装饰器，大致结构分几层嵌套函数？", "三层：最外层接重试次数参数，中间层接被装饰函数，最内层 wrapper 执行循环捕获异常"),
                ],
            },
            BankQuestion {
                id: "qa_m13".into(),
                group: "Python 与自动化".into(),
                question: "Pytest 里 fixture、conftest.py 和 parametrize 怎么用？接口自动化怎么做好上下游依赖和数据清理？".into(),
                probe: "测开/自动化岗位最高频核心题，检验框架落地经验。".into(),
                keywords: "pytest,fixture,conftest,parametrize,接口自动化,数据清理,依赖,allure".into(),
                rubric: vec![
                    must("讲清 fixture 四级作用域（function/class/module/session）及 yield 前后置清理"),
                    must("讲清 conftest.py 跨文件共享夹具、parametrize 数据驱动"),
                    must("讲清上下游依赖提取（JSONPath/正则存上下文变量）"),
                    must("讲清测试数据隔离与自造自清（防污染环境和并发冲突）"),
                    bonus("提到 pytest-xdist 并发、rerunfailures 重跑或 Allure 报告"),
                ],
                avoid: vec![
                    "所有用例都依赖库里写死的固定老数据，从不考虑清理和并发冲突".into(),
                ],
                steps: vec!["Pytest 三剑客用法".into(), "上下游参数关联".into(), "测试数据自造自清".into(), "并发与报告插件".into()],
                answer: "Pytest 最核心的就是 fixture、conftest 和 parametrize。fixture 支持 function、class、module、session 四级作用域，用 yield 分隔前置造数和后置清理，哪怕用例断言挂了 yield 后面的清理代码也照样执行；把登录态和数据库连接放进 conftest.py 里，同级和子目录用例无需 import 就能直接注入；再配合 parametrize 读 YAML 或 JSON 文件实现数据驱动。实际落接口自动化时，上下游依赖比如登录拿 token、下单拿 orderId，我会用 JSONPath 提取写进当前用例上下文变量池供下一步渲染；最关键的是数据治理，尽量做到每条用例自造自清，前置调接口造唯一测试数据、后置 yield 清理，绝不硬编码依赖库里固定老数据，这样上 pytest-xdist 多进程并发跑也不会互相污染。".into(),
                follow_ups: vec![
                    fu("如果用 pytest-xdist 多进程并发执行，session 级别的 fixture 会执行几次？怎么解决？", "每个 worker 进程都会执行一次，需要通过文件锁（FileLock）把全局初始化共享到临时文件"),
                ],
            },
            BankQuestion {
                id: "qa_m14".into(),
                group: "Python 与自动化".into(),
                question: "UI 自动化（Selenium / Playwright）经常误报不稳定，你们怎么提升稳定性？PO 模式是怎么落地的？".into(),
                probe: "检验是否真的踩过 UI 自动化脆弱维护的坑。".into(),
                keywords: "ui自动化,selenium,playwright,po模式,显式等待,元素定位,稳定性".into(),
                rubric: vec![
                    must("讲清 PO（Page Object）分层思想：页面定位操作与业务用例断言解耦"),
                    must("禁止 time.sleep 死等，改用显式等待（WebDriverWait）或 Playwright 自动等待"),
                    must("讲清稳定元素定位策略（推动加 data-testid / 唯一 ID > CSS > 相对 XPath）"),
                    bonus("补充失败截图/Trace 留档、只覆盖 P0 核心主干（测试金字塔思维）"),
                ],
                avoid: vec![
                    "遇到不稳定只会不断加大 time.sleep(10) 或全量页面都上 UI 自动化".into(),
                ],
                steps: vec!["PO 分层降维护成本".into(), "等待机制治理".into(), "定位策略与失败留证".into(), "控制覆盖范围".into()],
                answer: "UI 自动化最怕一改页面全挂、网络一抖就误报。治理上我主要做四件事：第一落 Page Object 模式，把页面元素定位和操作动作封装进 Page 类，测试用例里只写业务流和断言，前端调样式改结构只需要改一处 Page；第二彻底禁掉 time.sleep 死等，Selenium 用 WebDriverWait 显式等待元素可点击或可见，或者直接上 Playwright 利用它自带的自动等待和接口拦截能力；第三优化定位方式，优先推动前端给关键元素加稳定的 data-testid 或唯一 ID，其次简洁 CSS，尽量不用脆弱的绝对 XPath；第四遵循测试金字塔，UI 自动化只盯核心冒烟主流程，配好失败自动截图和录像方便排查，把大量细节校验下沉到接口层。".into(),
                follow_ups: vec![
                    fu("显式等待和隐式等待同时设置会有什么坑？", "两者混用会导致超时时间叠加产生不可预期的长等待，官方建议只用显式等待"),
                ],
            },
            BankQuestion {
                id: "qa_m15".into(),
                group: "Java 与并发".into(),
                question: "讲讲 Java 中 HashMap 的底层数据结构和扩容机制，ConcurrentHashMap 在 JDK 8 是怎么保证线程安全的？".into(),
                probe: "Java 测试开发必考高频底层题。".into(),
                keywords: "hashmap,concurrenthashmap,红黑树,扩容,负载因子,线程安全,java".into(),
                rubric: vec![
                    must("JDK 8 结构：数组 + 链表 + 红黑树，链表长度>=8且数组长度>=64转树"),
                    must("扩容机制：默认初始容量 16、负载因子 0.75、每次 2 倍扩容保持 2 的幂次"),
                    must("HashMap 并发不安全表现（数据覆盖/JDK7 死循环）"),
                    must("ConcurrentHashMap JDK 8 实现：CAS 插入空桶 + synchronized 锁单个桶头节点"),
                ],
                avoid: vec![
                    "把 JDK 7 的 Segment 分段锁当成 JDK 8 的 ConcurrentHashMap 实现".into(),
                ],
                steps: vec!["HashMap JDK8 结构与树化条件".into(), "负载因子与 2 倍扩容".into(), "ConcurrentHashMap 细粒度锁".into()],
                answer: "JDK 8 里 HashMap 底层是数组加链表加红黑树。put 的时候会拿 key 的 hashCode 高低 16 位做异或降低碰撞，再按数组长度减一做位与定位桶位置——这也是为什么容量必须是 2 的幂次。默认初始容量 16、负载因子 0.75，元素超过阈值就 2 倍扩容；当单个桶的链表长度达到 8 且数组总长度大于等于 64 时会转成红黑树，避免极端哈希冲突退化成 O(n) 查找。因为 HashMap 多线程并发 put 会出现值覆盖等问题，高并发必须用 ConcurrentHashMap：JDK 8 放弃了老版本的 Segment 分段锁，改成空桶直接用 CAS 无锁写入，发生冲突时只用 synchronized 锁住当前这一个桶的头节点，读操作配合 volatile 节点几乎无锁，并发度高了很多。".into(),
                follow_ups: vec![
                    fu("为什么链表长度到 8 且数组要 >= 64 才树化，数组不到 64 时会做什么？", "数组不到 64 时优先触发扩容重新散列，而不是过早树化增加内存和旋转开销"),
                ],
            },
            BankQuestion {
                id: "qa_m16".into(),
                group: "Java 与并发".into(),
                question: "Java 里 synchronized 和 ReentrantLock 有什么区别？ThreadLocal 怎么用，为什么容易内存泄漏？".into(),
                probe: "检验 Java 并发安全底子以及测开并发隔离意识。".into(),
                keywords: "synchronized,reentrantlock,threadlocal,内存泄漏,锁,aqs,java".into(),
                rubric: vec![
                    must("对比 synchronized（JVM 关键字、自动释放、锁升级）与 ReentrantLock（AQS API、可中断/超时/公平锁、需 finally 手动释放）"),
                    must("讲清 ThreadLocal 的线程副本隔离用途（如自动化并发隔离 WebDriver/请求上下文）"),
                    must("讲清 ThreadLocal 内存泄漏根因（ThreadLocalMap 中 key 是弱引用回收后 value 仍强引用，线程池复用线程不会销毁，必须用完 remove()）"),
                ],
                avoid: vec![
                    "说“synchronized 一定比 ReentrantLock 慢很多”（JDK 6 锁升级后常规场景性能接近）".into(),
                ],
                steps: vec!["两类锁核心对比".into(), "ThreadLocal 测试并发用法".into(), "弱引用与 remove 防泄漏".into()],
                answer: "synchronized 是 JVM 层面的关键字，进入退出同步块自动加解锁不容易漏放，JDK 6 之后经过偏向锁、轻量级锁到重量级锁升级优化，常规场景性能已经很好；ReentrantLock 是 Java API 层基于 AQS 的显式锁，优势是功能更灵活，支持公平锁、可中断、尝试获取和超时等待，还能建多个 Condition 精确唤醒，但必须在 finally 里手动 unlock。ThreadLocal 则是空间换时间，给每个线程存独立副本——比如在 Java 并行跑自动化用例时，常拿它隔离每个线程独立的 WebDriver 或请求上下文。它之所以会内存泄漏，是因为底层 ThreadLocalMap 的 Entry 里 key 是弱引用、value 是强引用，一旦外部引用断了 key 被 GC 收掉，value 还挂在线程上；如果线程来自线程池一直复用不销毁，value 就永远回收不掉，所以每次用完必须在 finally 里主动调用 remove()。".into(),
                follow_ups: vec![
                    fu("volatile 能不能替代 synchronized 来保证 i++ 线程安全？", "不能，volatile 只保证可见性和禁止指令重排，不保证读-改-写复合操作的原子性"),
                ],
            },
            BankQuestion {
                id: "qa_m17".into(),
                group: "Java 与并发".into(),
                question: "JVM 内存区域怎么划分？如果压测或线上 Java 服务突然 CPU 100% 或 OOM，你怎么排查定位？".into(),
                probe: "测开与性能测试必杀题：是否真正会用 JDK 工具链定位问题。".into(),
                keywords: "jvm,内存区域,gc,oom,cpu飙高,jstack,jmap,arthas".into(),
                rubric: vec![
                    must("区分线程私有区（虚拟机栈、本地方法栈、程序计数器）与线程共享区（堆、元空间）"),
                    must("给出 CPU 飙高标准排查链：top → top -Hp 找线程 → 转 16 进制 → jstack 看堆栈"),
                    must("给出 OOM/内存泄漏排查链：jstat 看 GC 趋势 → jmap dump 堆快照 → MAT 分析 GC Roots"),
                    bonus("提到配置 -XX:+HeapDumpOnOutOfMemoryError 或线上用 Arthas 诊断"),
                ],
                avoid: vec![
                    "只说“重启服务看看”或者只背内存分区名称不会实操排障".into(),
                ],
                steps: vec!["私有区 vs 共享区".into(), "CPU 100% 四步定位法".into(), "OOM 堆转储与 GC 排查".into()],
                answer: "JVM 运行时内存分为线程私有和线程共享两块：私有的是虚拟机栈、本地方法栈和程序计数器，共享的是堆和方法区（JDK 8 叫元空间），对象实例主要在堆的新生代和老年代里分配和回收。压测或线上遇到 Java CPU 飙高，我会用四步定位：先 top 找到 Java 进程 PID，再 top -Hp PID 找出最耗 CPU 的线程 TID，接着用 printf 转成十六进制，最后 jstack PID 过滤那个十六进制线程号，直接就能看出是业务代码死循环、正则回溯还是疯狂 Full GC。如果是 OOM 或怀疑内存泄漏，先用 jstat -gcutil 看老年代是不是每次 Full GC 后都降不下来，再配合启动参数自动生成或用 jmap 导出堆 Dump，放进 MAT 里顺着大对象和 GC Roots 引用链就能找到泄露点，条件允许也会直接上 Arthas 无侵入查看。".into(),
                follow_ups: vec![
                    fu("如果压测时发现应用频繁 Full GC 但没 OOM，响应时间毛刺很大，你会重点看什么？", "看堆内存配置是否过小、新生代晋升过快、有没有一次性查全表的大对象或缓存未设淘汰上限"),
                ],
            },
            BankQuestion {
                id: "qa_m18".into(),
                group: "性能与排障".into(),
                question: "让你用 JMeter 对一个核心下单/查询接口做性能压测，完整流程怎么走？怎么判断拐点和定位瓶颈？".into(),
                probe: "检验真实性能测试方法论，区别于只会填线程数点运行的初学者。".into(),
                keywords: "性能测试,压测,jmeter,tps,qps,rt,拐点,瓶颈,并发".into(),
                rubric: vec![
                    must("完整流程：明确指标目标 → 贴近生产的铺底数据 → 阶梯加压找拐点 → 监控定位优化复测"),
                    must("准确说出核心指标（TPS/QPS、P95/P99 响应时间而非只看均值、错误率、服务器资源）"),
                    must("说出 JMeter 实战规范（非 GUI 命令行施压、禁查看结果树、参数化防打缓存失真）"),
                    must("由外到内分层定瓶颈（压测机/网络 → 网关 → 应用线程/GC/锁 → DB 慢SQL/连接池/Redis）"),
                ],
                avoid: vec![
                    "在空表上用固定参数在 JMeter GUI 界面开着查看结果树压测".into(),
                ],
                steps: vec!["目标与生产量级铺底".into(), "JMeter 施压避坑".into(), "阶梯加压看拐点与 P99".into(), "分层定位系统瓶颈".into()],
                answer: "做性能压测核心不是把并发调高跑一下，而是科学找拐点和定瓶颈。第一步先对齐业务目标（比如目标 TPS、P99 响应时间和错误率红线），然后必须按生产量级铺底测试数据——空表根本压不出慢 SQL 和索引问题。第二步写 JMeter 脚本时把请求参数做 CSV 参数化避免全打中缓存失真，正式压测一定用非 GUI 命令行模式且关掉查看结果树，防止压测机自己先 OOM，单机不够就分布式施压。第三步采用阶梯加压观察拐点：只要 TPS 不再随并发上升、P95/P99 响应时间陡增或者报错率抬头，就说明撞到系统瓶颈了。第四步由外到内排瓶颈：先排除压测机自身和带宽，再看 Nginx 连接数、应用侧 CPU/线程池/Full GC，最后落到数据库慢查询、行锁等待、连接池打满和 Redis 热点 Key。".into(),
                follow_ups: vec![
                    fu("压测时服务器 CPU 只有 20%，但 TPS 死活上不去、响应时间越来越长，可能是什么瓶颈？", "典型 IO/锁阻塞：数据库连接池耗尽、行锁/分布式锁竞争、下游第三方接口慢或 Tomcat 线程数配太小"),
                ],
            },
            BankQuestion {
                id: "qa_m19".into(),
                group: "SQL 与 Linux".into(),
                question: "MySQL 索引底层为什么用 B+ 树？怎么用 EXPLAIN 分析慢查询，常见索引失效场景有哪些？".into(),
                probe: "检验数据库底层原理和测开日常 SQL 排障能力。".into(),
                keywords: "mysql,索引,b+树,explain,慢查询,索引失效,回表,覆盖索引,最左前缀".into(),
                rubric: vec![
                    must("B+ 树优势：非叶子只存键、树矮胖仅 3~4 层磁盘 IO 少；叶子双向链表极利范围查询排序"),
                    must("EXPLAIN 关键列：type（忌 ALL）、key、rows、Extra（Using index / filesort / temporary）"),
                    must("至少说出 4 个索引失效场景（违反最左前缀、索引列加函数/计算、隐式类型转换、前导 % 模糊、OR 含无索引列）"),
                    bonus("讲清聚簇索引、二级索引回表与覆盖索引"),
                ],
                avoid: vec![
                    "说“B+ 树每个节点都存整行数据”或答不出 EXPLAIN 看哪几列".into(),
                ],
                steps: vec!["B+ 树两核心优势".into(), "回表与覆盖索引".into(), "EXPLAIN 关键字段".into(), "五大索引失效坑".into()],
                answer: "MySQL InnoDB 选 B+ 树主要有两个优势：一是非叶子节点只存索引键不存整行数据，单页能塞下更多索引项，千万级数据树高也就三四层，查一次只需要极少次磁盘 IO；二是所有数据按顺序挂在叶子节点并用双向链表串起来，做范围查询和排序特别快。主键索引就是聚簇索引，二级索引叶子只存主键值，查非索引列要再回主键树查一次叫回表，如果查询字段全被联合索引包住就叫覆盖索引免回表。排查慢 SQL 我先跑 EXPLAIN，重点盯 type 尽量避开 ALL 全表扫描、key 看实际命中了哪个索引、rows 看预估扫描行数，还有 Extra 警惕 Using filesort 和 temporary。最常见的索引失效坑是联合索引不满足最左前缀、在索引列上做函数运算、字符串不加引号触发隐式类型转换、LIKE 前导百分号模糊查询，以及 OR 两边有列没建索引。".into(),
                follow_ups: vec![
                    fu("联合索引 (a, b, c)，查询 WHERE a = 1 AND b > 2 AND c = 3，能用到哪几列索引？", "能用到 a 和 b，b 是范围查询会导致后面的 c 无法走索引精确匹配"),
                ],
            },
            BankQuestion {
                id: "qa_m20".into(),
                group: "SQL 与 Linux".into(),
                question: "SQL 事务有哪四个隔离级别、MySQL 默认哪个？平时在 Linux 服务器上排查日志和进程常用哪些命令？".into(),
                probe: "综合考察数据库事务基础与 Linux 排障高频命令熟练度。".into(),
                keywords: "事务,隔离级别,mvcc,脏读,幻读,linux,grep,awk,tail,ps,netstat,ss".into(),
                rubric: vec![
                    must("准确说出 4 个隔离级别（读未提交、读已提交 RC、可重复读 RR、串行化）及解决的问题"),
                    must("指出 MySQL 默认 RR（可重复读），靠 MVCC 快照读 + 间隙锁/临键锁抑制幻读"),
                    must("说出 Linux 排障高频命令组合（tail -f / grep 查日志、ps / ss 查进程端口、top / df / free 看资源）"),
                ],
                avoid: vec![
                    "记混 MySQL 默认隔离级别或连 grep/tail 基本排障命令都说不连贯".into(),
                ],
                steps: vec!["四隔离级别与并发问题".into(), "MySQL 默认 RR 原理".into(), "Linux 日志/进程/资源三类排障命令".into()],
                answer: "SQL 事务有四个隔离级别：读未提交会有脏读；读已提交 RC 解决了脏读，但同一事务两次读可能结果不一致叫不可重复读；可重复读 RR 解决了不可重复读，这也是 MySQL InnoDB 的默认级别，它靠 MVCC 快照读保证同一事务视图一致，当前读配合临键锁很大程度抑制了幻读；最高的串行化加表锁完全隔离但并发极低。平时在 Linux 查测试环境问题我主要用三类命令：看日志用 tail -f 实时盯流，配合 grep -n -C 5 按 TraceId 或 ERROR 搜上下文，统计高频报错接口会用 awk 加 sort 和 uniq -c；查服务进程和端口占用用 ps -ef 配合 ss -tulnp 或 netstat；看服务器资源瓶颈用 top 看 CPU、free -h 看内存、df -h 查是不是磁盘满了导致写日志或入库报错。".into(),
                follow_ups: vec![
                    fu("怎么用一条 Linux 命令查出最近 1000 行日志里包含 ERROR 且统计出现次数最多的前 5 类报错？", "tail -n 1000 app.log | grep ERROR | awk ... | sort | uniq -c | sort -nr | head -n 5"),
                ],
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_qa_bank_has_20_well_formed_questions() {
        let bank = build_default_qa_bank();
        assert_eq!(bank.questions.len(), 20);
        for q in &bank.questions {
            assert!(!q.id.is_empty());
            assert!(!q.group.is_empty());
            assert!(!q.question.is_empty());
            assert!(!q.rubric.is_empty());
            assert!(!q.answer.is_empty());
        }
    }

    #[test]
    fn parse_and_strip_verdict_works_cleanly() {
        let rubric = vec![must("点1"), must("点2"), bonus("加分")];
        let raw = "<verdict>{\"score\": 84, \"items\": [\"hit\", \"hit\", \"partial\"], \"majorError\": false}</verdict>\n\n### 逐项复盘\n都不错\n### 一句话改进建议\n多提一个并发边界。\n### 升级版口述示范\n我一般直接抓包定界。";
        let score = parse_verdict(raw, &rubric, 0, 1).expect("parse score");
        assert_eq!(score.total, 84);
        assert_eq!(score.must_hit, 2);
        assert_eq!(score.must_total, 2);
        assert_eq!(score.recommended_next, "follow_up");

        let stripped = strip_verdict(raw);
        assert!(!stripped.contains("<verdict>"));
        assert_eq!(
            extract_md_section(&stripped, "一句话改进建议"),
            "多提一个并发边界。"
        );
        assert_eq!(
            extract_md_section(&stripped, "升级版口述示范"),
            "我一般直接抓包定界。"
        );
    }

    #[test]
    fn bank_and_practice_convert_into_kb_cards() {
        let bank = build_default_qa_bank();
        let bank_cards = bank_to_reference_cards(&bank);
        assert_eq!(bank_cards.len(), 20);
        assert!(bank_cards[0].id.starts_with("bank_"));

        let prac = vec![PracticeEntry {
            id: "p1".into(),
            timestamp_ms: 1,
            category: "接口与网络".into(),
            question: "HTTP 401 和 403 区别".into(),
            user_answer: "一个未登录一个无权限".into(),
            better_answer: "401 是未认证，403 是已认证无权限。".into(),
            takeaway: "补一个实际测试例子".into(),
            score: Some(88),
            must_hit: 2,
            must_total: 2,
        }];
        let prac_cards = practice_to_reference_cards(&prac);
        assert_eq!(prac_cards.len(), 1);
        assert!(prac_cards[0].quick_cue.contains("88"));
    }
}
