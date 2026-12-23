use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbCard {
    pub id: String,
    pub category: String,
    pub title: String,
    pub keywords: String,
    pub quick_cue: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbSearchHit {
    pub id: String,
    pub category: String,
    pub title: String,
    pub quick_cue: String,
    pub detail: String,
    pub score: f64,
    pub keyword_hits: usize,
    #[serde(default = "default_kb_source")]
    pub source: String,
}

fn default_kb_source() -> String {
    "core".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbSnapshot {
    pub cards: Vec<KbCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KbImportResult {
    pub added: usize,
    pub snapshot: KbSnapshot,
}

#[derive(Debug, Serialize, Deserialize)]
struct KbDiskFile {
    #[serde(default)]
    #[allow(dead_code)]
    version: u32,
    cards: Vec<KbCard>,
}

struct IndexedCard {
    kw_tokens: Vec<String>,
    title_lower: String,
    doc_len: f64,
}

pub struct KnowledgeBase {
    cards: Vec<KbCard>,
    bank_cards: Vec<KbCard>,
    practice_cards: Vec<KbCard>,
    index: Vec<IndexedCard>,
    inv_index: HashMap<String, Vec<(usize, usize)>>,
    avg_doc_len: f64,
    warning: Option<String>,
    file_unreadable: bool,
}

impl Default for KnowledgeBase {
    fn default() -> Self {
        let mut kb = Self {
            cards: build_default_presets(),
            bank_cards: Vec::new(),
            practice_cards: Vec::new(),
            index: Vec::new(),
            inv_index: HashMap::new(),
            avg_doc_len: 1.0,
            warning: None,
            file_unreadable: false,
        };
        kb.rebuild_index();
        kb
    }
}

fn stop_bigrams() -> HashSet<&'static str> {
    [
        "什么", "怎么", "如何", "为啥", "为什么", "一下", "介绍", "可以", "就是", "一个", "我们",
        "你们", "你的", "我的", "这个", "那个", "这些", "那些", "哪些", "哪里", "哪个", "哪种",
        "区别", "不同", "对比", "问题", "解决", "实现", "设计", "方案", "系统", "项目", "进行",
        "通过", "使用", "主要", "比较", "应该", "需要", "一般", "通常", "原理", "机制", "核心",
        "聊聊", "讲讲", "说说", "具体", "详细", "如果", "时候", "里面", "方面", "场景", "常见",
    ]
    .into_iter()
    .collect()
}

fn is_cjk(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

fn tokenize_for_search(normalized_lower: &str) -> (Vec<String>, Vec<String>) {
    let mut ascii_words = Vec::new();
    let mut cjk_bigrams = Vec::new();
    let mut cur_ascii = String::new();
    let mut cjk_chars: Vec<char> = Vec::new();

    let flush_ascii = |cur: &mut String, out: &mut Vec<String>| {
        if cur.len() >= 2 {
            out.push(std::mem::take(cur));
        } else {
            cur.clear();
        }
    };

    let flush_cjk = |chars: &mut Vec<char>, out: &mut Vec<String>| {
        if chars.len() >= 2 {
            for pair in chars.windows(2) {
                let mut bg = String::with_capacity(6);
                bg.push(pair[0]);
                bg.push(pair[1]);
                out.push(bg);
            }
        } else if chars.len() == 1 {
            out.push(chars[0].to_string());
        }
        chars.clear();
    };

    for ch in normalized_lower.chars() {
        if ch.is_ascii() {
            flush_cjk(&mut cjk_chars, &mut cjk_bigrams);
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '+') {
                cur_ascii.push(ch);
            } else {
                flush_ascii(&mut cur_ascii, &mut ascii_words);
            }
        } else {
            flush_ascii(&mut cur_ascii, &mut ascii_words);
            if is_cjk(ch) {
                cjk_chars.push(ch);
            } else {
                flush_cjk(&mut cjk_chars, &mut cjk_bigrams);
            }
        }
    }
    flush_ascii(&mut cur_ascii, &mut ascii_words);
    flush_cjk(&mut cjk_chars, &mut cjk_bigrams);

    (ascii_words, cjk_bigrams)
}

/// ASCII word-boundary-aware substring check ("ss" will not match inside "xss"/"session").
pub fn contains_term_smart(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() || haystack_lower.len() < needle_lower.len() {
        return false;
    }
    let bytes = haystack_lower.as_bytes();
    let nbytes = needle_lower.as_bytes();
    let need_left = nbytes.first().is_some_and(|b| b.is_ascii_alphanumeric());
    let need_right = nbytes.last().is_some_and(|b| b.is_ascii_alphanumeric());

    let mut start = 0;
    while let Some(rel) = haystack_lower[start..].find(needle_lower) {
        let pos = start + rel;
        let left_ok = !need_left || pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric();
        let end = pos + needle_lower.len();
        let right_ok = !need_right || end >= bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        // Advance safely to next UTF-8 character boundary.
        if let Some(ch) = haystack_lower[pos..].chars().next() {
            start = pos + ch.len_utf8();
        } else {
            break;
        }
    }
    false
}

/// Canonical ASR homophone & transliteration normalization tailored for Software Testing interviews.
pub fn normalize_asr_terms(text: &str) -> String {
    let mut s = text.to_lowercase();
    const ALIASES: &[(&str, &str)] = &[
        ("派泰斯特", "pytest"),
        ("排特斯特", "pytest"),
        ("派测试", "pytest"),
        ("py test", "pytest"),
        ("赛里尼姆", "selenium"),
        ("塞尔尼姆", "selenium"),
        ("塞莱尼姆", "selenium"),
        ("普莱赖特", "playwright"),
        ("普雷赖特", "playwright"),
        ("play right", "playwright"),
        ("杰米特", "jmeter"),
        ("鸡米特", "jmeter"),
        ("j meter", "jmeter"),
        ("波斯特曼", "postman"),
        ("post man", "postman"),
        ("阿鲁尔", "allure"),
        ("菲德勒", "fiddler"),
        ("费德勒", "fiddler"),
        ("查尔斯", "charles"),
        ("瑞斯特", "restassured"),
        ("rest assured", "restassured"),
        ("特斯特恩吉", "testng"),
        ("test ng", "testng"),
        ("杰尤尼特", "junit"),
        ("j unit", "junit"),
        ("阿皮艾", "api"),
        ("a p i", "api"),
        ("杰森", "json"),
        ("j son", "json"),
        ("j w t", "jwt"),
        ("吉尔", "gil"),
        ("g i l", "gil"),
        ("哈什迈普", "hashmap"),
        ("hash map", "hashmap"),
        ("瑞迪斯", "redis"),
        ("雷迪斯", "redis"),
        ("卡夫卡", "kafka"),
        ("詹金斯", "jenkins"),
        ("多克", "docker"),
        ("买塞阔", "mysql"),
        ("迈塞阔", "mysql"),
        ("my sql", "mysql"),
        ("恩金克斯", "nginx"),
        ("spring boot", "springboot"),
        ("西艾西迪", "cicd"),
        ("ci/cd", "cicd"),
        ("ci cd", "cicd"),
        ("t p s", "tps"),
        ("q p s", "qps"),
        ("o o m", "oom"),
        ("g c", "gc"),
        ("s q l", "sql"),
        ("x path", "xpath"),
        ("page object", "po模式"),
        ("p o 模式", "po模式"),
        ("魔客", "mock"),
        ("莫克", "mock"),
        ("b加树", "b+树"),
        ("b+ 树", "b+树"),
        ("红黑树", "红黑树"),
        ("a合测试", "黑盒测试"),
        ("黑客色", "黑盒测试"),
        ("黑盒色", "黑盒测试"),
        ("白合测试", "白盒测试"),
        ("莫德巴斯", "modbus"),
        ("魔德巴斯", "modbus"),
        ("猫德巴斯", "modbus"),
        ("杰特林克斯", "jetlinks"),
        ("怀尔沙克", "wireshark"),
        ("投弟", "投递"),
        ("海耳", "海尔"),
        ("list命令", "linux命令"),
        ("list 命令", "linux命令"),
        ("查入志", "查日志"),
        ("入志", "日志"),
        ("菲德勒", "fiddler"),
        ("查尔斯", "charles"),
        ("查尔兹", "charles"),
    ];
    for (from, to) in ALIASES {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }
    s
}

/// Query-side normalization: canonical ASR correction + non-destructive QA synonym expansion.
pub fn normalize_query_terms(text: &str) -> String {
    let mut s = normalize_asr_terms(text);
    const SYNONYMS: &[(&str, &str)] = &[
        ("等价类", "边界值 黑盒 测试用例设计"),
        ("边界值", "等价类 黑盒 测试用例设计"),
        ("因果图", "判定表 正交法 测试用例设计"),
        ("怎么测", "测试用例 功能 异常 边界 性能 安全"),
        ("漏测", "线上故障 线上bug 复盘 测试左移"),
        ("线上故障", "漏测 线上bug 复盘"),
        ("偶现", "必现 复现 定位 日志 抓包"),
        ("开发不认", "扯皮 拒绝修复 bug争议 沟通"),
        ("不认", "扯皮 bug争议 沟通"),
        ("弱网", "超时 重试 幂等 断网 抓包"),
        ("抓包", "fiddler charles 接口定位 前后端"),
        ("鉴权", "cookie session token jwt 401 403"),
        ("状态码", "401 403 502 504 http"),
        ("慢查询", "explain 索引 b+树 回表 覆盖索引"),
        ("索引失效", "最左前缀 explain 慢查询 mysql"),
        ("内存泄漏", "oom gc 堆转储 jmap arthas"),
        ("深拷贝", "浅拷贝 copy deepcopy 引用"),
        ("装饰器", "闭包 functools wraps 语法糖"),
        ("生成器", "yield 迭代器 协程"),
        ("锁", "synchronized reentrantlock cas volatile"),
        ("线程池", "corepoolsize 拒绝策略 阻塞队列"),
        ("压测", "jmeter tps qps rt 拐点 性能测试"),
        ("元素定位", "xpath css 显式等待 po模式 selenium playwright"),
        ("反问", "反问面试官 结尾提问 还有什么想问"),
    ];
    for (trigger, extra) in SYNONYMS {
        if contains_term_smart(&s, trigger) && !contains_term_smart(&s, extra) {
            s.push(' ');
            s.push_str(extra);
        }
    }
    s
}

/// Extracts the untouched verbatim body from a personal card marked with `【原题逐字直出...】`.
pub fn extract_verbatim_body(detail: &str) -> Option<String> {
    let trimmed = detail.trim_start();
    if !trimmed.starts_with("【原题逐字直出") {
        return None;
    }
    let close_idx = trimmed.find('】')?;
    let rest = trimmed[close_idx + '】'.len_utf8()..].trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

fn split_keywords(raw: &str) -> Vec<String> {
    raw.split([',', '，', ';', '；', '\n', '|', '、'])
        .map(|s| s.trim().to_lowercase())
        .filter(|s| s.len() >= 2)
        .collect()
}

fn generate_card_id(prefix: &str, existing: &[KbCard]) -> String {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut seq = existing.len() + 1;
    loop {
        let candidate = format!("{prefix}_{ts}_{seq}");
        if !existing.iter().any(|c| c.id == candidate) {
            return candidate;
        }
        seq += 1;
    }
}

pub fn kb_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("failed resolving config directory: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed creating config directory: {e}"))?;
    Ok(dir.join("knowledge_base.json"))
}

impl KnowledgeBase {
    pub fn load_or_seed(app: &AppHandle) -> Self {
        let Ok(path) = kb_file_path(app) else {
            return Self::default();
        };

        if path.exists() {
            let raw = match fs::read_to_string(&path) {
                Ok(content) => content,
                Err(_) => {
                    return Self {
                        file_unreadable: true,
                        warning: Some(
                            "knowledge_base.json 无法读取，当前临时使用内置软件测试预设且暂停写入。"
                                .to_string(),
                        ),
                        ..Self::default()
                    };
                }
            };

            if let Ok(disk) = serde_json::from_str::<KbDiskFile>(&raw) {
                let valid_cards: Vec<KbCard> = disk
                    .cards
                    .into_iter()
                    .filter(|c| {
                        !c.title.trim().is_empty()
                            && (!c.quick_cue.trim().is_empty() || !c.detail.trim().is_empty())
                    })
                    .collect();
                let mut kb = Self {
                    cards: valid_cards,
                    bank_cards: Vec::new(),
                    practice_cards: Vec::new(),
                    index: Vec::new(),
                    inv_index: HashMap::new(),
                    avg_doc_len: 1.0,
                    warning: None,
                    file_unreadable: false,
                };
                kb.rebuild_index();
                return kb;
            }

            if !raw.trim().is_empty() {
                let bak = path.with_extension("json.broken.bak");
                let _ = fs::copy(&path, bak);
            }
            return Self {
                warning: Some(
                    "knowledge_base.json 格式有误（已备份为 .broken.bak），当前临时加载软件测试默认预设。"
                        .to_string(),
                ),
                ..Self::default()
            };
        }

        let kb = Self::default();
        let _ = kb.save(app);
        kb
    }

    pub fn save(&self, app: &AppHandle) -> Result<(), String> {
        if self.file_unreadable {
            return Err("启动时无法读取 knowledge_base.json，为避免覆盖原内容已暂停保存".into());
        }
        let path = kb_file_path(app)?;
        let tmp = path.with_extension("json.tmp");
        let payload = KbDiskFile {
            version: 1,
            cards: self.cards.clone(),
        };
        let serialized = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("failed serializing knowledge base: {e}"))?;
        fs::write(&tmp, serialized)
            .map_err(|e| format!("failed writing temp knowledge base: {e}"))?;
        fs::rename(&tmp, &path).or_else(|_| {
            let _ = fs::remove_file(&path);
            fs::rename(&tmp, &path).map_err(|e| format!("failed saving knowledge base: {e}"))
        })
    }

    pub fn snapshot(&self) -> KbSnapshot {
        KbSnapshot {
            cards: self.cards.clone(),
            warning: self.warning.clone(),
        }
    }

    /// Injects runtime mock-interview bank & saved practice answers into unified `<1ms` retrieval
    /// without mutating `knowledge_base.json` on disk.
    pub fn set_runtime_references(
        &mut self,
        bank_cards: Vec<KbCard>,
        practice_cards: Vec<KbCard>,
    ) {
        self.bank_cards = bank_cards;
        self.practice_cards = practice_cards;
        self.rebuild_index();
    }

    fn total_searchable(&self) -> usize {
        self.cards.len() + self.bank_cards.len() + self.practice_cards.len()
    }

    fn card_with_source(&self, mut idx: usize) -> (&KbCard, &'static str) {
        if idx < self.cards.len() {
            return (&self.cards[idx], "core");
        }
        idx -= self.cards.len();
        if idx < self.bank_cards.len() {
            return (&self.bank_cards[idx], "bank");
        }
        idx -= self.bank_cards.len();
        (&self.practice_cards[idx], "practice")
    }

    pub fn reset_to_presets(&mut self, app: &AppHandle) -> Result<KbSnapshot, String> {
        self.cards = build_default_presets();
        self.warning = None;
        self.file_unreadable = false;
        self.rebuild_index();
        self.save(app)?;
        Ok(self.snapshot())
    }

    pub fn upsert_card(&mut self, app: &AppHandle, mut card: KbCard) -> Result<KbSnapshot, String> {
        card.title = card.title.trim().to_string();
        card.category = if card.category.trim().is_empty() {
            "自定义".to_string()
        } else {
            card.category.trim().to_string()
        };
        card.keywords = card.keywords.trim().to_string();
        card.quick_cue = card.quick_cue.trim().to_string();
        card.detail = card.detail.trim().to_string();
        if card.title.is_empty() {
            return Err("卡片标题不能为空".to_string());
        }
        if card.quick_cue.is_empty() && card.detail.is_empty() {
            return Err("记忆锚点与详细内容不能同时为空".to_string());
        }
        if card.id.trim().is_empty() {
            card.id = generate_card_id("kb", &self.cards);
        }
        if let Some(existing) = self.cards.iter_mut().find(|c| c.id == card.id) {
            *existing = card;
        } else {
            self.cards.push(card);
        }
        self.rebuild_index();
        self.save(app)?;
        Ok(self.snapshot())
    }

    pub fn delete_card(&mut self, app: &AppHandle, id: &str) -> Result<KbSnapshot, String> {
        let prev = self.cards.len();
        self.cards.retain(|c| c.id != id);
        if self.cards.len() != prev {
            self.rebuild_index();
            self.save(app)?;
        }
        Ok(self.snapshot())
    }

    /// Parses Markdown text split by `## ` / `### ` headings (respecting fenced ``` blocks).
    pub fn import_markdown(
        &mut self,
        app: &AppHandle,
        md: &str,
        default_category: &str,
    ) -> Result<KbImportResult, String> {
        let category = if default_category.trim().is_empty() {
            "导入笔记".to_string()
        } else {
            default_category.trim().to_string()
        };
        let mut cur_title = String::new();
        let mut cur_body = String::new();
        let mut added = 0usize;
        let mut in_fence = false;

        let mut flush = |title: &mut String, body: &mut String, cards: &mut Vec<KbCard>| {
            let t = title.trim().to_string();
            let b = body.trim().to_string();
            if !t.is_empty() && !b.is_empty() {
                let first_line = b
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim();
                let cue: String = first_line.chars().take(72).collect();
                let id = generate_card_id("md", cards);
                cards.push(KbCard {
                    id,
                    category: category.clone(),
                    title: t.clone(),
                    keywords: t,
                    quick_cue: cue,
                    detail: b,
                });
                added += 1;
            }
            title.clear();
            body.clear();
        };

        for raw_line in md.lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                in_fence = !in_fence;
                cur_body.push_str(line);
                cur_body.push('\n');
                continue;
            }
            if !in_fence && (trimmed.starts_with("## ") || trimmed.starts_with("### ")) {
                flush(&mut cur_title, &mut cur_body, &mut self.cards);
                if let Some((_, rest)) = trimmed.split_once(' ') {
                    cur_title = rest.trim().to_string();
                }
            } else if !in_fence && trimmed.starts_with("# ") && cur_title.is_empty() {
                cur_title = trimmed.trim_start_matches("# ").trim().to_string();
            } else if !trimmed.is_empty() || !cur_body.is_empty() {
                cur_body.push_str(line);
                cur_body.push('\n');
            }
        }
        flush(&mut cur_title, &mut cur_body, &mut self.cards);

        if added > 0 {
            self.rebuild_index();
            self.save(app)?;
        }
        Ok(KbImportResult {
            added,
            snapshot: self.snapshot(),
        })
    }

    fn rebuild_index(&mut self) {
        self.index.clear();
        self.inv_index.clear();
        let stops = stop_bigrams();
        let total = self.total_searchable();
        let mut total_len = 0.0;

        for doc_id in 0..total {
            let (card, _) = self.card_with_source(doc_id);
            let title_lower = normalize_asr_terms(&card.title);
            let kw_tokens = split_keywords(&normalize_asr_terms(&card.keywords));
            let combined = normalize_asr_terms(&format!(
                "{} {} {} {}",
                card.title, card.keywords, card.quick_cue, card.detail
            ));
            let (ascii_w, cjk_bg) = tokenize_for_search(&combined);
            let mut tf: HashMap<String, usize> = HashMap::new();
            let mut doc_terms = 0usize;
            for w in ascii_w {
                *tf.entry(w).or_insert(0) += 1;
                doc_terms += 1;
            }
            for bg in cjk_bg {
                if stops.contains(bg.as_str()) {
                    continue;
                }
                *tf.entry(bg).or_insert(0) += 1;
                doc_terms += 1;
            }
            let doc_len = (doc_terms.max(1)) as f64;
            total_len += doc_len;

            for (term, freq) in tf {
                self.inv_index.entry(term).or_default().push((doc_id, freq));
            }
            self.index.push(IndexedCard {
                kw_tokens,
                title_lower,
                doc_len,
            });
        }
        self.avg_doc_len = if total == 0 {
            1.0
        } else {
            (total_len / total as f64).max(1.0)
        };
    }

    /// Hybrid `<1ms` retrieval across Core KB + Mock Bank + Saved Practice History.
    pub fn search(&self, query: &str, top_k: usize, min_score: f64) -> Vec<KbSearchHit> {
        let card_count = self.total_searchable();
        if card_count == 0 || query.trim().is_empty() || top_k == 0 {
            return Vec::new();
        }

        let q_norm = normalize_query_terms(query);
        let (q_ascii, q_cjk) = tokenize_for_search(&q_norm);
        let stops = stop_bigrams();
        let mut q_terms: HashSet<String> = HashSet::new();
        for w in q_ascii {
            q_terms.insert(w);
        }
        for bg in q_cjk {
            if !stops.contains(bg.as_str()) {
                q_terms.insert(bg);
            }
        }

        let n_docs = card_count as f64;
        const K1: f64 = 1.2;
        const B: f64 = 0.65;
        let mut bm25_scores = vec![0.0f64; card_count];

        for term in &q_terms {
            let Some(postings) = self.inv_index.get(term) else {
                continue;
            };
            let df = postings.len() as f64;
            let idf = ((n_docs - df + 0.5) / (df + 0.5) + 1.0).ln();
            if idf <= 0.0 {
                continue;
            }
            for &(doc_id, tf_u) in postings {
                let tf = tf_u as f64;
                let dl = self.index[doc_id].doc_len;
                let denom = tf + K1 * (1.0 - B + B * (dl / self.avg_doc_len));
                bm25_scores[doc_id] += idf * (tf * (K1 + 1.0)) / denom;
            }
        }

        let mut scored: Vec<KbSearchHit> = Vec::with_capacity(card_count);
        for i in 0..card_count {
            let (card, src) = self.card_with_source(i);
            let idx = &self.index[i];
            let mut score = bm25_scores[i] * 0.9;
            let mut kw_hits = 0usize;

            for kw in &idx.kw_tokens {
                if contains_term_smart(&q_norm, kw) {
                    kw_hits += 1;
                    let has_ascii = kw.bytes().any(|b| b.is_ascii_alphanumeric());
                    let w = if has_ascii && kw.len() >= 6 {
                        4.8
                    } else if has_ascii {
                        3.6
                    } else if kw.chars().count() >= 3 {
                        4.2
                    } else {
                        3.0
                    };
                    score += w;
                }
            }

            if !idx.title_lower.is_empty() && contains_term_smart(&q_norm, &idx.title_lower) {
                score += 4.5;
            }

            // Gently prioritize the candidate's own polished mock-practice answers and curated bank rubrics.
            if score >= min_score {
                if src == "practice" {
                    score += 1.5;
                } else if src == "bank" {
                    score += 0.5;
                }
                scored.push(KbSearchHit {
                    id: card.id.clone(),
                    category: card.category.clone(),
                    title: card.title.clone(),
                    quick_cue: card.quick_cue.clone(),
                    detail: card.detail.clone(),
                    score,
                    keyword_hits: kw_hits,
                    source: src.to_string(),
                });
            }
        }

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.keyword_hits.cmp(&a.keyword_hits))
        });
        scored.truncate(top_k);
        scored
    }

    /// High-confidence deterministic matcher for personal cards explicitly marked with
    /// `【原题逐字直出...】`. Returns `(hit, untouched_body)` when the question unambiguously
    /// asks the exact stored question (skipping scenario swaps, comparisons, and deep drills).
    pub fn match_verbatim_exact(&self, query: &str) -> Option<(KbSearchHit, String)> {
        let q_norm = normalize_asr_terms(query);
        let trimmed = q_norm.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 96 {
            return None;
        }

        const SCENARIO_SWAP_TERMS: &[&str] = &[
            "空调",
            "洗衣机",
            "冰箱",
            "水杯",
            "电梯",
            "购物车",
            "微信发红包",
            "发红包",
            "扫码",
            "朋友圈",
            "抖音",
            "美团",
            "反问",
            "职业规划",
            "期望薪资",
            "薪资",
        ];
        const DEEP_DRILL_TERMS: &[&str] = &[
            "如果挂了",
            "如果宕机",
            "怎么优化",
            "底层源码",
            "手写",
            "手撕",
            "写一段",
            "写个脚本",
        ];
        const COMPARE_TERMS: &[&str] = &["区别", "对比", "不同", " vs "];

        let mut candidates: Vec<(usize, f64, usize, String)> = Vec::new();
        for (i, card) in self.cards.iter().enumerate() {
            let Some(body) = extract_verbatim_body(&card.detail) else {
                continue;
            };
            let Some(idx) = self.index.get(i) else {
                continue;
            };

            let mut matched: Vec<&str> = idx
                .kw_tokens
                .iter()
                .filter(|kw| contains_term_smart(trimmed, kw))
                .map(String::as_str)
                .collect();
            if matched.is_empty() {
                continue;
            }
            matched.sort_by_key(|kw| std::cmp::Reverse(kw.len()));
            let mut kept: Vec<&str> = Vec::new();
            for kw in matched {
                if !kept.iter().any(|longer| longer.contains(kw)) {
                    kept.push(kw);
                }
            }

            let mut kw_score = 0.0f64;
            for kw in &kept {
                let chars = kw.chars().count();
                let is_ascii = kw.bytes().all(|b| b.is_ascii());
                let w = if chars >= 5 {
                    8.0
                } else if chars == 4 || (is_ascii && kw.len() >= 4) {
                    6.5
                } else if chars == 3 {
                    4.5
                } else {
                    2.5
                };
                kw_score += w;
            }
            candidates.push((i, kw_score, kept.len(), body));
        }

        candidates.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.2.cmp(&a.2))
        });

        let (best_i, best_score, best_hits, best_body) = candidates.first()?.clone();
        if best_score < 6.5 {
            return None;
        }
        if let Some((_, second_score, _, _)) = candidates.get(1)
            && *second_score >= 4.5
            && best_score < second_score * 1.25
        {
            return None;
        }

        let card = &self.cards[best_i];
        let card_meta = normalize_asr_terms(&format!("{} {}", card.title, card.keywords));
        if SCENARIO_SWAP_TERMS
            .iter()
            .any(|t| trimmed.contains(t) && !card_meta.contains(t))
        {
            return None;
        }
        if DEEP_DRILL_TERMS
            .iter()
            .any(|t| trimmed.contains(t) && !card_meta.contains(t))
        {
            return None;
        }
        if COMPARE_TERMS.iter().any(|t| trimmed.contains(t))
            && !(card_meta.contains("区别")
                || card_meta.contains("对比")
                || card_meta.contains("分工")
                || card_meta.contains("不同")
                || card_meta.contains(" vs "))
        {
            return None;
        }

        Some((
            KbSearchHit {
                id: card.id.clone(),
                category: card.category.clone(),
                title: card.title.clone(),
                quick_cue: card.quick_cue.clone(),
                detail: card.detail.clone(),
                score: best_score,
                keyword_hits: best_hits,
                source: "kb".to_string(),
            },
            best_body,
        ))
    }

    /// Formats Top-K local KB hits for User Prompt injection (keeps System Prompt 100% static for Prefix Cache).
    pub fn format_for_llm_prompt(hits: &[KbSearchHit]) -> String {
        if hits.is_empty() {
            return String::new();
        }
        let mut out = String::from(
            "\n\n<local_kb_reference>\n以下为本地软件测试三层知识库毫秒检索命中的高优参考（若命中【★模拟练题已沉淀】优先沿用候选人考前练顺的话术；若命中【★岗位题库高优参考】务必遵守【避坑/禁说】红线；弱相关或无关则忽略）：\n",
        );
        for (i, h) in hits.iter().enumerate() {
            let tag = match h.source.as_str() {
                "practice" => "【★模拟练题已沉淀】",
                "bank" => "【★岗位题库高优参考】",
                _ => "",
            };
            out.push_str(&format!(
                "{}. {}[{}] {}\n   - 速记锚点：{}\n   - 详细要点：{}\n",
                i + 1,
                tag,
                h.category,
                h.title,
                h.quick_cue,
                h.detail
            ));
        }
        out.push_str("</local_kb_reference>");
        out
    }
}

fn card(
    id: &str,
    category: &str,
    title: &str,
    keywords: &str,
    quick_cue: &str,
    detail: &str,
) -> KbCard {
    KbCard {
        id: id.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        keywords: keywords.to_string(),
        quick_cue: quick_cue.to_string(),
        detail: detail.to_string(),
    }
}

pub fn build_default_presets() -> Vec<KbCard> {
    vec![
        card(
            "qa_01",
            "测试基础",
            "黑盒测试用例设计方法（等价类 / 边界值 / 判定表 / 场景法 / 正交法）",
            "等价类,边界值,判定表,因果图,场景法,正交法,状态迁移,错误推测,测试用例设计,黑盒测试",
            "单输入用等价类+边界值(上点/离点/内点) · 多条件组合用判定表/正交法 · 业务流程用场景法(主干+异常分支)",
            "实际项目不会机械套一种方法，而是按场景组合：1) 单字段校验（如金额、手机号、密码长度）用「等价类划分 + 边界值分析」，重点盯上点、离点、内点及空值/特殊字符；2) 多条件强耦合规则（如满减优惠券+会员等级+库存状态）用「判定表/因果图」防漏组合，因子过多时用「正交实验法」压缩用例数保覆盖；3) 端到端业务流（下单-支付-退款）用「场景法 + 状态迁移图」串主干流与异常流；4) 最后用「错误推测法」补并发重复提交、弱网超时等高频线上坑。",
        ),
        card(
            "qa_02",
            "测试基础",
            "万能场景「怎么测」（登录 / 下单 / 支付 / 上传 / 购物车 / 搜索）",
            "怎么测,测试点,设计测试用例,登录,支付,下单,文件上传,搜索,购物车,二维码,电梯,水杯",
            "功能(正/逆向) → 界面/交互 → 异常/边界(空值/弱网/幂等/并发) → 接口与数据一致性 → 安全(越权/注入/加密) → 性能与兼容",
            "遇到「给你一个 XX 功能怎么测」，先定主流程再做六维拆解：1) 核心功能（正常流、必填/格式/长度边界、状态流转）；2) 异常与容错（弱网/断网、接口超时、重复点击防重/幂等、并发扣减超卖）；3) 前后端与落库校验（前端拦截后抓包绕过直调接口、DB 事务一致性、缓存与库同步）；4) 安全（未登录访问、水平/垂直越权 IDOR、SQL 注入/XSS、敏感信息脱敏与 HTTPS 传输）；5) 性能（高频接口压测 RT/TPS、大文件/大数据量分页）；6) 兼容与易用性（多端/浏览器/分辨率、文案提示清晰度）。",
        ),
        card(
            "qa_03",
            "测试基础",
            "Bug 生命周期、严重级别/优先级划分 & 偶现 Bug 排查定位",
            "bug生命周期,严重级别,优先级,偶现,无法复现,复现,提bug,缺陷管理,闭环",
            "状态:新建→指派→修复→待验证→关闭(或Reopen) · 偶现靠「保留现场(日志/录屏/抓包)+控变量(环境/数据/并发)+提低频记录」",
            "Bug 生命周期核心是可追溯闭环：New → Assigned → In Progress → Fixed → Retest → Closed（未通过则 Reopen；非问题/延后需留评审记录）。严重度看技术影响（致命阻断/严重核心受损/一般/建议），优先级看发版紧急度（如首页错别字严重度低但优先级高）。遇到偶现 Bug 绝不轻易放过：1) 第一时间留全现场（后端 TraceId 日志、客户端 Console/Network HAR、设备/账号/时间戳）；2) 按变量拆解排查（是否是缓存过期、定时任务、异步竞态、特定脏数据或弱网重试引起）；3) 尝试脚本高频循环或并发压测把偶现变必现；4) 即使暂时无法 100% 复现，也带齐日志证据提单跟开发共查代码逻辑。",
        ),
        card(
            "qa_04",
            "测试基础",
            "线上漏测 / 线上故障复盘 & 测试左移右移质量闭环",
            "漏测,线上bug,线上故障,复盘,测试左移,测试右移,质量保障,提测质量",
            "先止血回滚再复盘根因(需求/用例/环境/监控) · 左移抓需求评审与自测准入 · 右移补灰度/巡检/告警",
            "发生线上漏测时分两步走：1) 应急止血：先配合回滚、切流或降级止损，保留现场日志与数据快照；2) 根因复盘（对事不对人）：按 5-Why 查清漏在哪个环节——需求歧义、用例遗漏边界、测试环境与生产配置/数据量差异，还是开发最后顺手改代码未通知回归。改进落到机制上：测试左移（需求评审提前暴露隐性约束、联调前给开发冒烟清单卡准入、静态扫描/单测门禁）+ 测试右移（灰度发布小流量验证、核心链路定时拨测巡检、错误率/慢查询告警），同时把本次漏测场景固化进自动化回归集。",
        ),
        card(
            "qa_05",
            "测试基础",
            "开发不认 Bug / 认为是需求 / 拒绝修复怎么沟通",
            "开发不认,扯皮,拒绝修复,不是bug,需求争议,沟通,推诿",
            "先自查环境与PRD拿证据 → 对焦用户影响而非争对错 → 需求模糊拉产品定夺 → 临近发版按风险留单排期",
            "面对开发不认 Bug，切忌情绪化争论，按四步推进：1) 先自查再举证：确认测试环境、版本号、测试数据无误，带上 PRD 原文、抓包请求响应和后端报错日志；2) 站在用户和业务风险角度沟通：讲清楚“这个现象在线上会导致什么损失（资损/白屏/客诉）”，而非指责代码写得不好；3) 若属于需求文档没写清的灰色地带，直接拉产品经理三方拍板并补全文档；4) 若确实临近发版且改动风险大，评估影响面后经项目组共识可降级/延后至下个版本，但必须留工单跟踪闭环。",
        ),
        card(
            "qa_06",
            "测试基础",
            "测试金字塔、冒烟/回归/灰度测试与提测发版质量门禁",
            "测试金字塔,冒烟测试,回归测试,灰度发布,蓝绿,准入,准出,质量门禁,发版标准",
            "金字塔:底层单测最多→中间接口自动化→顶层UI精简 · 冒烟卡提测准入 · 回归靠分级(P0自动化+影响面分析)",
            "测试金字塔强调投资回报率：底层单元测试反馈最快、中层接口测试最稳且性价比最高（重点建设）、顶层 UI 自动化只覆盖核心冒烟主干以降低维护成本。提测准入靠「冒烟测试」（核心主流程不通过直接打回，避免浪费全员时间）；回归测试做「精准分级」：P0 核心路径靠 CI 自动化全跑，变动模块结合代码影响面做重点手工深测；上线准出明确红线：P0/P1 阻断与严重缺陷清零、回归通过率达标、关键接口无性能退化、灰度观测无新增异常日志。",
        ),
        card(
            "api_01",
            "接口与网络",
            "HTTP 常见状态码与 GET vs POST 区别",
            "http,状态码,401,403,404,405,429,500,502,503,504,get,post,幂等",
            "401未认证(缺/过期Token) vs 403无权限 · 502网关坏响应 vs 504上游超时 · GET幂等可缓存 vs POST非幂等放Body",
            "高频状态码精准区分：200 成功、301 永久重定向/302 临时重定向、304 协商缓存命中；400 参数格式错、401 Unauthorized（未登录或 Token 失效）、403 Forbidden（已登录但没权限访问该资源）、404 路径不存在、405 请求方法不允许、429 触发限流；500 服务端代码异常、502 Bad Gateway（上游服务挂了或返回非法响应）、503 服务过载/维护、504 Gateway Timeout（网关等上游超时）。GET 与 POST 本质是 HTTP 语义与幂等约定：GET 语义为查询且应幂等、参数放 URL 有长度限制且易留日志；POST 语义为提交/变更、参数放 Body 更适合大数据和敏感数据，但抓包依然可见，真正加密要靠 HTTPS。",
        ),
        card(
            "api_02",
            "接口与网络",
            "Cookie / Session / Token / JWT 鉴权机制与安全测试点",
            "cookie,session,token,jwt,鉴权,认证,授权,登录态,越权,csrf,xss",
            "Session存服务端(靠Cookie带sessionId) · JWT无状态自包含(Header.Payload.Signature) · 必测篡改/过期/重放/越权",
            "Cookie 是浏览器端存储的小数据并自动随同域请求携带；Session 把状态存在服务端（内存/Redis），通过 Cookie 里的 sessionId 关联，天然易做主动踢下线但集群需共享存储；Token/JWT 把用户身份与过期时间放进 Payload 并用服务端密钥签名（防篡改但默认不加密，不能放密码），服务端无状态校验适合微服务与移动端，缺点是签发后提前失效需配合黑名单或短有效期+RefreshToken。接口测试必测：无 Token/过期 Token 返 401、修改 Payload 验签失败、退出登录后旧 Token 失效、用 A 账号 Token 查/改 B 账号数据（水平越权）、普通用户调管理接口（垂直越权）、Cookie 配 HttpOnly/Secure/SameSite 防 XSS 窃取与 CSRF。",
        ),
        card(
            "api_03",
            "接口与网络",
            "接口测试核心要点、抓包排错（Fiddler / Charles）与前后端定位",
            "接口测试,抓包,fiddler,charles,前后端定位,mock,弱网,断点,har",
            "抓包三看:请求入参(看是否前端传错)→状态码与响应体(看后端逻辑)→页面渲染(看前端展示) · 弱网与Mock改包模拟异常",
            "前后端 Bug 界定是最常考的实战题：打开浏览器 DevTools Network 或 Fiddler/Charles 抓包——1) 先看 Request URL/Header/Body 是否符合接口文档：没发请求、参数漏传/类型错/编码错多半是前端问题；2) 再看 Response 状态码与 JSON：入参完全合规但返回 500、字段值算错、数据未落库或鉴权放行，基本是后端问题（附带 TraceId 查后端日志进一步确认）；3) 响应 JSON 正确但界面白屏、错位、未刷新或报错，则是前端渲染/状态管理问题。抓包工具还可做弱网限速、改包绕过前端校验测后端防线、Map Local/Breakpoint Mock 模拟 500/超时/极端数据。",
        ),
        card(
            "api_04",
            "接口与网络",
            "HTTPS 加密握手、TCP 三次握手/四次挥手与接口幂等性测试",
            "https,tls,ssl,tcp,三次握手,四次挥手,time_wait,幂等,超时,重试",
            "HTTPS=CA证书验身份+非对称协商密钥+对称加密传数据 · 三次握手防失效连接 · 幂等靠唯一业务键/token防重复扣款",
            "HTTPS 通过数字证书验证服务端身份，握手阶段用非对称加密安全协商会话密钥，后续业务数据全部走高速对称加密并做完整性校验（所以 Charles 抓 HTTPS 需信任其根证书做中间人解密）。TCP 三次握手确保双端收发能力正常并防止历史延迟 SYN 误建连接；四次挥手因全双工需双向分别 FIN/ACK，主动关闭端进入 TIME_WAIT（2MSL）防止最后 ACK 丢失及旧包串扰。测试中重点验证接口幂等性：支付/下单/领券在弱网超时重发、前端连点或并发相同请求号时，服务端应靠唯一幂等键/状态机 CAS 保证只生效一次，绝不重复扣款或生成脏单。",
        ),
        card(
            "auto_01",
            "自动化测试",
            "Pytest 核心机制（fixture / conftest / parametrize / 失败重跑 / Allure）",
            "pytest,fixture,conftest,parametrize,mark,allure,yield,hook,作用域,setup,teardown",
            "fixture按function/class/module/session复用+yield前后置 · conftest.py跨目录共享 · parametrize做数据驱动",
            "Pytest 相比 unittest 最大的优势是灵活的夹具与插件生态：1) `@pytest.fixture(scope=...)` 支持 function/class/module/session 四级作用域，用 `yield` 优雅分隔前置造数与后置清理，即使断言失败后置也会执行；2) `conftest.py` 无需显式 import 即可同级及子目录共享登录态、DB 连接和环境配置；3) `@pytest.mark.parametrize` 结合 YAML/JSON/Excel 实现参数化数据驱动；4) 常用插件：`pytest-xdist` 多进程并发提速、`pytest-rerunfailures` 针对网络抖动失败重跑、`allure-pytest` 生成带请求/响应附件的可视化报告；5) 还能用 `pytest_collection_modifyitems` 等 Hook 定制用例排序或中文编码。",
        ),
        card(
            "auto_02",
            "自动化测试",
            "接口自动化框架分层设计（依赖提取、测试数据隔离与清理、断言）",
            "接口自动化,自动化框架,数据驱动,依赖,关联,测试数据,造数,清理,断言,yaml,requests",
            "分层:用例数据(YAML)→业务API封装→公共基类(鉴权/日志/重试)→断言与数据隔离(自造自清不污染环境)",
            "一套易维护的接口自动化框架核心做好五层解耦：1) 配置与环境层（多套环境域名/账号/DB 隔离，密钥走环境变量）；2) 请求底层封装（统一 Session 复用、Token 注入与自动刷新、请求响应自动写入 Allure 附件、超时重试）；3) 业务接口对象层与 YAML/JSON 数据驱动分离，减少接口字段变更时的改造成本；4) 上下游参数依赖通过 JSONPath/正则提取到上下文变量池（如登录拿 token、下单拿 orderId 传给支付）；5) 最关键的「测试数据治理」：每条用例尽量自造自清（前置调接口造数 + yield 后置逻辑删除或清理），避免依赖固定历史数据导致并发跑挂或环境污染，断言则覆盖状态码、业务码、核心字段及必要时的 DB 落库核对。",
        ),
        card(
            "auto_03",
            "自动化测试",
            "UI 自动化（Selenium / Playwright）、PO 设计模式与元素不稳定治理",
            "ui自动化,selenium,playwright,po模式,显式等待,隐式等待,元素定位,稳定性,iframe",
            "PO分层(页面定位与业务用例解耦) · 禁死等sleep改显式等待 · 优先用data-testid/语义定位 · Playwright自带自动等待更稳",
            "UI 自动化最大的痛点是脆弱易误报，治理重点有三招：1) 采用 Page Object（PO）模式，把元素定位与页面操作封装在 Page 类，测试用例只写业务流与断言，前端改布局只需改一处 Page；2) 杜绝 `time.sleep` 硬等待，Selenium 用 `WebDriverWait + expected_conditions` 显式等待，或选用 Playwright 利用其内置自动等待（auto-waiting）与网络拦截能力；3) 定位优先级：推动前端加稳定测试属性 `data-testid` > 唯一 ID/语义 Role > 简洁 CSS 选择器 > 相对 XPath（避免绝对路径）；同时处理好 iframe 切换、动态弹窗拦截、失败自动截图与 Trace 留档。",
        ),
        card(
            "auto_04",
            "自动化测试",
            "CI/CD 持续集成接入（Jenkins / GitLab CI 质量门禁与报告通知）",
            "cicd,jenkins,gitlab,持续集成,流水线,定时任务,飞书,钉钉,allure报告,质量红线",
            "代码合并/定时触发流水线 → 容器化跑核心接口回归 → 生成Allure报告推飞书/钉钉 → 失败阻断发布",
            "自动化只有接进 CI/CD 才真正产生持续价值：1) 触发策略分级：开发提 PR/MR 时触发轻量 P0 冒烟集（3~5 分钟出结果），测试环境部署后跑全量接口回归，夜间定时跑全量+稳定性巡检；2) 运行环境用 Docker 镜像固化 Python/JDK/依赖版本，避免“本机能跑服务器报错”；3) 产出物自动归档 Allure 历史趋势报告，并通过 Webhook 把通过率、失败用例摘要和报告直链推到飞书/钉钉群；4) 对误报率高的用例设隔离机制并定期治理，确保团队信任自动化红灯。",
        ),
        card(
            "py_01",
            "Python",
            "Python 数据结构区别、可变/不可变对象与深浅拷贝",
            "python,list,tuple,dict,set,列表,元组,字典,集合,可变,不可变,深拷贝,浅拷贝,deepcopy",
            "可变:list/dict/set · 不可变:int/str/tuple(可做dict key) · 浅拷贝只拷外层引用,深拷贝递归复制嵌套对象",
            "核心区别：list 有序可变、tuple 有序不可变（可哈希，能作字典键，也常防意外修改）、dict 基于哈希表 O(1) 查找且 Python 3.7+ 保持插入顺序、set 去重与集合运算极快。深浅拷贝极易在测试数据模板复用时踩坑：直接赋值只是起别名指向同一对象；浅拷贝（`copy.copy` / 切片 `[:]` / `dict.copy()`）只复制最外层容器，嵌套的字典/列表仍共享同一内存引用，改内层会互相污染；深拷贝（`copy.deepcopy`）递归复制所有层级，修改互不影响——在接口参数化时从公共 payload 模板改字段，必须用 `deepcopy` 防用例间数据串扰。",
        ),
        card(
            "py_02",
            "Python",
            "Python 装饰器、生成器（yield）、内存管理与 GIL 全局解释器锁",
            "装饰器,decorator,闭包,wraps,生成器,yield,迭代器,gil,多线程,多进程,垃圾回收",
            "装饰器=闭包+functools.wraps(日志/重试/鉴权) · yield惰性省内存 · GIL限单核CPU并行:IO密集用线程/协程,CPU密集用多进程",
            "1) 装饰器本质是接收函数并返回包装函数的闭包，配合 `@functools.wraps` 保留原函数元信息，测试框架里常用来做接口耗时统计、失败自动重试、统一日志和权限校验；2) 生成器用 `yield` 按需惰性产出数据，读取几百 MB 日志或超大 CSV 测试数据时内存占用恒定极低；3) 内存管理以「引用计数」为主，辅以「标记-清除」解循环引用和「分代回收」提效；4) GIL 是 CPython 保护对象引用计数的互斥锁，导致同一进程内多线程无法同时跑满多核 CPU，但遇到网络/文件 IO 会释放 GIL——所以接口并发请求（IO 密集）用多线程或 `asyncio` 很高效，而大批量加密/解析计算（CPU 密集）需用 `multiprocessing` 多进程。",
        ),
        card(
            "java_01",
            "Java",
            "Java 集合核心（ArrayList vs LinkedList、HashMap 与 ConcurrentHashMap）",
            "java,arraylist,linkedlist,hashmap,concurrenthashmap,红黑树,扩容,hash冲突,集合",
            "HashMap(JDK8):数组+链表+红黑树(链>=8且表>=64转树,负载因子0.75,2倍扩容) · 并发用ConcurrentHashMap(CAS+synchronized锁桶头)",
            "1) ArrayList 底层动态数组，随机访问 O(1)，默认初始 10、1.5 倍扩容，尾插快中间插删需移动元素；LinkedList 双向链表，内存开销更大且按索引查 O(n)，日常绝大多数场景 ArrayList 更优；2) HashMap 在 JDK8 采用数组 + 链表 + 红黑树，key 的 hash 高低 16 位异或降冲突，数组长度必为 2 的幂次以便 `(n-1)&hash` 取模；负载因子 0.75 平衡空间与冲突，链表长度达到 8 且数组长度≥64 时树化防止查询退化到 O(n)；3) HashMap 非线程安全（多线程扩容或覆盖会丢数据），并发场景用 ConcurrentHashMap：JDK8 放弃分段锁，改用「CAS 无锁插入空桶 + synchronized 只锁当前桶头节点」，锁粒度极细、读操作 volatile 无锁高并发。",
        ),
        card(
            "java_02",
            "Java",
            "Java 并发与锁（synchronized vs ReentrantLock、volatile、ThreadLocal、线程池）",
            "synchronized,reentrantlock,volatile,threadlocal,线程池,threadpoolexecutor,cas,死锁,并发",
            "synchronized自动释放+锁升级(偏向→轻量→重量) vs ReentrantLock可中断/超时/公平锁 · 线程池7参数先核心→队列→最大→拒绝策略",
            "1) `synchronized` 是 JVM 关键字，自动加解锁不易漏放，JDK6 后有锁升级优化；`ReentrantLock` 基于 AQS，支持可中断、超时获取、公平锁和多条件队列 `Condition`，必须 `finally` 手动 unlock；2) `volatile` 保证可见性与禁止指令重排（内存屏障），但不保证复合操作（如 `i++`）原子性；3) `ThreadLocal` 为每线程存独立副本（测试框架常用来隔离并发用例的 WebDriver 或请求上下文），用完务必 `remove()` 防线程池复用导致内存泄漏与数据串号；4) 线程池 7 核心参数执行顺序：核心线程数 → 满后入阻塞队列 → 队列满再扩到最大线程数 → 都满走拒绝策略（生产建议手动创建 `ThreadPoolExecutor` 配有界队列，不用 `Executors` 防止 OOM）。",
        ),
        card(
            "java_03",
            "Java",
            "Java JVM 内存结构、垃圾回收（GC）与 OOM / CPU 飙高排查",
            "jvm,内存模型,堆,栈,方法区,元空间,gc,垃圾回收,g1,oom,cpu飙高,jstack,jmap,arthas",
            "堆(新生代Eden/S0/S1+老年代)共享,栈线程私有 · 查CPU:top -Hp→printf 16进制→jstack定位 · 查OOM:jmap dump+MAT分析大对象",
            "JVM 运行时数据区：线程私有（虚拟机栈、本地方法栈、程序计数器）+ 线程共享（堆、元空间）。对象优先在 Eden 分配，经历多次 Minor GC 存活进入老年代，大对象直接进老年代，老年代空间不足触发 Full GC/Mixed GC（JDK8+ 常用 G1 分 Region 可控停顿）。性能测试或线上排障常考排查步骤：1) CPU 100%：`top` 找 Java PID → `top -Hp PID` 找最耗 CPU 线程 TID → `printf '%x\n' TID` 转十六进制 → `jstack PID | grep -A 30 16进制TID` 定位死循环、锁竞争或频繁 Full GC 线程；2) OOM/内存泄漏：用 `jstat -gcutil` 看老年代回收后是否降不下来，配 `-XX:+HeapDumpOnOutOfMemoryError` 或 `jmap -dump` 导出堆快照用 MAT/JProfiler 查 GC Roots 泄露链，也可直接用 Arthas 线上无侵入观测。",
        ),
        card(
            "java_04",
            "Java",
            "Java 测试技术栈（JUnit 5 / TestNG / RestAssured / Mockito）",
            "junit,junit5,testng,restassured,mockito,java自动化,参数化,数据提供者,打桩",
            "TestNG擅长@DataProvider参数化/分组/并发依赖 · RestAssured链式given/when/then写接口极爽 · Mockito隔离下游依赖",
            "Java 体系下测试开发常用组合：1) TestNG 相比传统 JUnit4 更贴合集成/接口测试，支持 `@DataProvider` 数据驱动、分组执行（smoke/regression）、用例依赖 `dependsOnMethods` 和原生多线程并发；JUnit 5 则以 `@ParameterizedTest`、扩展模型 `@ExtendWith` 和 Spring Boot 生态集成见长；2) RestAssured 采用 BDD 风格 `given().header().body().when().post().then().statusCode(200).body(...)`，原生支持 JSONPath 提取与 Schema 校验；3) Mockito 在单元/微服务接口测试中对支付、短信等外部第三方接口打桩（`@Mock` / `when().thenReturn()` / `verify()`），避免外部不稳定阻断测试。",
        ),
        card(
            "perf_01",
            "性能测试",
            "性能测试全流程、核心指标（TPS/RT/拐点）与 JMeter 压测排障",
            "性能测试,压测,jmeter,tps,qps,rt,并发,吞吐量,拐点,瓶颈,负载,压力测试,阶梯加压",
            "流程:指标建模→数据铺底→阶梯加压找拐点(TPS不再涨/RT陡升/报错)→分层定瓶颈(压测机→网关→应用CPU/GC/线程池→DB/Redis)",
            "性能测试核心是「看拐点、定瓶颈」：1) 关键指标：并发用户数、TPS/QPS（吞吐量）、平均与 P95/P99 响应时间（不能只看平均值被长尾掩盖）、错误率、服务器 CPU/内存/IO/网络；2) JMeter 实战要点：压测数据量级必须贴近生产（空表压不出索引问题）、用非 GUI 命令行模式跑压测且禁用「查看结果树」防压测机自己 OOM、单机打不满时用分布式施压、动态参数靠 CSV + 关联提取避免全打中缓存失真；3) 定位瓶颈从外到内排查：先排除施压机与网络带宽限制，再看 Nginx/网关连接数，接着查应用侧线程阻塞/慢锁/频繁 Full GC，最后看 MySQL 慢 SQL/行锁等待、连接池打满和 Redis 热点大 Key。",
        ),
        card(
            "sql_01",
            "SQL 与 Linux",
            "MySQL 索引底层（B+ 树、聚簇/回表/覆盖索引）与 Explain 慢查询排查",
            "mysql,索引,b+树,聚簇索引,回表,覆盖索引,最左前缀,explain,慢查询,索引失效",
            "InnoDB B+树矮胖3~4层且叶子双向链表利范围查 · 看Explain的type/key/rows/Extra · 避开函数/隐式类型转换/前导%导致失效",
            "InnoDB 默认用 B+ 树索引：非叶子节点只存键值不存行数据，单页能放更多索引项、树高通常 3~4 层，且叶子节点用双向链表串联，范围查询和排序极快。主键索引即聚簇索引（叶子存整行），二级索引叶子存主键值，查非索引列需二次查主键树即「回表」；若查询列全在联合索引里则是「覆盖索引（Extra: Using index）」免回表最快。慢查询先跑 `EXPLAIN` 重点看 `type`（避免 ALL 全表扫描，至少 range/ref）、`key`（实际命中索引）、`rows` 和 `Extra`（警惕 Using filesort / Using temporary）。常见索引失效坑：违反联合索引最左前缀、在索引列做函数/运算、字符串不加引号触发隐式类型转换、`LIKE '%abc'` 前导模糊、OR 两侧有未建索引列。",
        ),
        card(
            "sql_02",
            "SQL 与 Linux",
            "SQL 事务隔离级别（MVCC）、高频手写 SQL 与 Linux 排障三剑客",
            "事务,acid,隔离级别,脏读,不可重复读,幻读,mvcc,join,group by,窗口函数,linux,grep,awk,sed,netstat,ps,tail",
            "MySQL默认RR(靠MVCC快照读+间隙锁防幻读) · 高频SQL:LEFT JOIN/GROUP BY+HAVING/ROW_NUMBER() · Linux:tail -f/grep/awk/ps/ss/df",
            "1) 事务隔离级别：读未提交（脏读）、读已提交 RC（解脏读）、可重复读 RR（MySQL 默认，靠 MVCC ReadView 解不可重复读，当前读配 Next-Key Lock 抑制幻读）、串行化；2) 面试高频 SQL 套路：多表保留主表用 `LEFT JOIN`（过滤条件放 `ON` 还是 `WHERE` 结果截然不同）、分组筛选先 `WHERE` 后 `GROUP BY` 再 `HAVING`、每组 Top-N 直接用窗口函数 `ROW_NUMBER() OVER(PARTITION BY ... ORDER BY ... DESC)`；3) Linux 测开排障高频命令：`tail -f` / `grep -n -C 5` 实时查报错日志、`awk`/`sort`/`uniq -c` 统计高频报错 IP 或接口、`ps -ef` + `ss -tulnp` 查进程端口、`top`/`free -h`/`df -h` 查 CPU 内存与磁盘满导致的写入失败。",
        ),
        card(
            "soft_01",
            "通用面试",
            "面试结尾高分反问面试官（软件测试 / 测开向）",
            "反问,反问面试官,还有什么想问,有什么问题想问,最后有什么问题,问我",
            "选2个问:①团队测试自动化与质量痛点 ②版本迭代节奏与测试介入深度 ③入职前3个月最看重的产出",
            "结尾反问挑 2 个贴合岗位的问题，展现专业度与主动性：1) 【质量与效率痛点】“咱们团队目前在测试保障上，最希望重点提升的是接口/自动化覆盖率、精准回归效率，还是性能与稳定性专项？”2) 【协作与流程】“团队日常的迭代节奏大概是怎样的，测试一般从需求评审阶段介入有多深？”3) 【成长预期】“如果我有幸加入，前 3 个月团队最希望我能快速上手并扛起哪一块工作？”",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asr_homophone_normalization_restores_testing_terms() {
        assert_eq!(
            normalize_asr_terms("请讲讲派泰斯特的 fixture 和杰米特压测"),
            "请讲讲pytest的 fixture 和jmeter压测"
        );
        assert_eq!(
            normalize_asr_terms("哈什迈普和瑞迪斯以及吉尔锁"),
            "hashmap和redis以及gil锁"
        );
    }

    #[test]
    fn contains_term_smart_respects_ascii_word_boundaries() {
        assert!(contains_term_smart("check api status", "api"));
        assert!(!contains_term_smart("rapid testing", "api"));
        assert!(contains_term_smart("python里的gil是什么", "gil"));
    }

    #[test]
    fn default_presets_match_software_testing_queries_fast() {
        let kb = KnowledgeBase::default();
        assert!(kb.cards.len() >= 20);

        let hits_pytest = kb.search("派泰斯特的 fixture 和 conftest 怎么用", 3, 3.0);
        assert!(!hits_pytest.is_empty());
        assert_eq!(hits_pytest[0].id, "auto_01");

        let hits_sql = kb.search("买塞阔的索引为什么会失效，explain 怎么看", 3, 3.0);
        assert!(!hits_sql.is_empty());
        assert_eq!(hits_sql[0].id, "sql_01");

        let hits_http = kb.search("HTTP 401 和 403 有什么区别", 3, 3.0);
        assert!(!hits_http.is_empty());
        assert_eq!(hits_http[0].id, "api_01");

        let hits_hashmap = kb.search("哈什迈普底层数据结构和扩容机制", 3, 3.0);
        assert!(!hits_hashmap.is_empty());
        assert_eq!(hits_hashmap[0].id, "java_01");
    }

    #[test]
    fn runtime_practice_cards_surface_in_unified_search() {
        let mut kb = KnowledgeBase::default();
        kb.set_runtime_references(
            Vec::new(),
            vec![card(
                "prac_custom_1",
                "练题沉淀·接口与网络",
                "支付回调幂等测试怎么测",
                "支付回调,幂等,重复通知",
                "重放同一笔回调报文验证状态机与唯一流水约束",
                "我用抓包重放同一笔支付成功回调，确认订单只入账一次。",
            )],
        );
        let hits = kb.search("支付回调重复通知幂等怎么测", 3, 3.0);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].source, "practice");
        assert_eq!(hits[0].id, "prac_custom_1");
    }

    #[test]
    fn verbatim_exact_match_returns_untouched_body_and_guards_false_positives() {
        let mut kb = KnowledgeBase {
            cards: vec![
                card(
                    "q01",
                    "个人定稿",
                    "Q01 个人自我介绍",
                    "自我介绍,个人自我介绍,个人介绍",
                    "自我介绍速记",
                    "【原题逐字直出：同题原样输出】\n面试官您好，我是软件工程在读硕士。",
                ),
                card(
                    "q03",
                    "个人定稿",
                    "Q03 暑期实习项目介绍",
                    "项目介绍,介绍你的项目,暑期实习,tcp项目",
                    "项目速记",
                    "【原题逐字直出：同题原样输出】\n这个项目是暑期实习做的物联网 Modbus TCP 模块。",
                ),
                card(
                    "q04",
                    "个人定稿",
                    "Q04 Modbus TCP 协议原理与报文结构",
                    "modbus tcp,modbus协议,报文结构",
                    "协议速记",
                    "【原题逐字直出：同题原样输出】\nModbus TCP 走 502 端口。",
                ),
                card(
                    "q20",
                    "个人定稿",
                    "Q20 为什么投递测试岗",
                    "为什么投,投递测试岗,求职动机",
                    "动机速记",
                    "【原题逐字直出：同题原样输出】\n投递这个岗位主要有两点原因。",
                ),
                card(
                    "q26",
                    "个人定稿",
                    "Q26 抓包工具与分析",
                    "什么工具抓包,抓包工具,请求和响应,抓包",
                    "抓包速记",
                    "【原题逐字直出：同题原样输出】\n我按场景配合用两类抓包工具。",
                ),
                card(
                    "q27",
                    "个人定稿",
                    "Q27 常用 Linux 命令",
                    "linux命令,常用linux命令,查日志,监控服务器资源",
                    "Linux速记",
                    "【原题逐字直出：同题原样输出】\n我平时在测试环境用 Linux 主要分四块。",
                ),
            ],
            ..KnowledgeBase::default()
        };
        kb.rebuild_index();

        let (h1, b1) = kb
            .match_verbatim_exact("同学来一个自我介绍。")
            .expect("self intro verbatim");
        assert_eq!(h1.id, "q01");
        assert_eq!(b1, "面试官您好，我是软件工程在读硕士。");

        let (h3, b3) = kb
            .match_verbatim_exact("同学，接下来你介绍你的项目。")
            .expect("project intro verbatim");
        assert_eq!(h3.id, "q03");
        assert_eq!(b3, "这个项目是暑期实习做的物联网 Modbus TCP 模块。");

        let (h26, b26) = kb
            .match_verbatim_exact("平时用什么工具抓包？拿到请求和响应后重点分析什么？")
            .expect("capture tool verbatim");
        assert_eq!(h26.id, "q26");
        assert_eq!(b26, "我按场景配合用两类抓包工具。");

        let (h27, b27) = kb
            .match_verbatim_exact("常见的list命令有哪些？如果查入志监控服务器资源以及排查异常。")
            .expect("linux homophone verbatim");
        assert_eq!(h27.id, "q27");
        assert_eq!(b27, "我平时在测试环境用 Linux 主要分四块。");

        // Guard checks: comparisons, scenario swaps, and single weak keywords must NOT force verbatim.
        assert!(kb.match_verbatim_exact("Modbus TCP 和 HTTP 有什么区别？").is_none());
        assert!(kb.match_verbatim_exact("给你一个空调控制器你怎么测？").is_none());
        assert!(kb.match_verbatim_exact("抓包证书怎么配置？").is_none());
    }
}
