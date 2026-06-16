# 构建 `surgeon`：一个解析 Surge profile 格式的 Rust 库指南

> 工作名沿用上一轮选定的 `surgeon`（surge + on，"在 Surge 配置上做精准操作"）。下文所有出现的 crate 名都可以整体替换。

这份指南讲的是**怎么从零搭起这个库**——架构怎么分层、解析器怎么写、API 怎么设计、怎么测试和发布——而不是把成品代码贴给你。代码片段都是骨架/示意,用来说明结构,不是可直接编译的完整实现。

---

## 0. 先定原则

在写任何代码之前,把下面几条立住,后面所有取舍都从这里推导:

- **宽进严出(Postel 原则)。** Surge 格式**没有正式规范**,官方手册是参考、但会随版本漂移,而且第三方写的配置千奇百怪。结构层解析必须**几乎永不硬失败**:遇到不认识的 section、不认识的规则类型、不认识的参数,一律原样保留,而不是报错丢弃。
- **两层模型(这是全篇最重要的设计决策)。** 仿照 `toml` / `toml_edit` 的做法:底层是一个**保真的文档模型**(保留行序、注释、空行、原始文本),上层是按需构建的**类型化视图**(把 `[Rule]` 解释成 `Vec<Rule>` 等)。先有文档层,类型层是它的"读法"。
- **不偷偷做 I/O。** `#!include` 和远程 managed profile 指向别的文件/URL,但**解析一段文本的库不应该自己去读盘或联网**。把 include 解析成一个"指令节点"记录下来,把"要不要去把它取回来拼接"作为调用方可选的一步(opt-in resolver)。
- **没有规范,就用语料代替规范。** 把真实世界的 Surge 配置(GitHub gist、公开仓库、自己的配置)收集成一个语料库,让"能解析 + 能往返"这件事由语料来验证。这比任何手写测试都重要。

---

## 1. 先把语法搞清楚

这是整个库的地基。Surge profile 是 **INI-like**,但**不是纯 INI**——它的复杂度几乎全在"每个 section 各有各的行语法"上。

**整体结构。** 文本按 `[Section]` 头分段。`[General]`、`[MITM]`、`[Replica]` 这类用 `key = value`;`[Proxy]`、`[Proxy Group]`、`[Rule]`、`[Host]`、`[URL Rewrite]`、`[Header Rewrite]`、`[Body Rewrite]`、`[Script]` 这类用逗号分隔的行。

**行有三种形态**,把它们识别清楚,解析器就成了一半:

1. **`key = value`** —— 标量赋值。出现在 `[General]` 等。
   `dns-server = 223.5.5.5, 119.29.29.29`(注意 value 内部还可以有逗号)
2. **`name = 类型, 参数...`** —— 命名条目,左边是名字,右边是一个有类型的逗号语法。出现在 `[Proxy]`、`[Proxy Group]`。
   `MyProxy = ss, example.com, 8388, encrypt-method=aes-256-gcm, password=xxxx`
3. **`类型, 参数...`** —— 无名字的有类型行,首 token 是类型。出现在 `[Rule]`。
   `DOMAIN-SUFFIX, google.com, PROXY, no-resolve`

注意第 1、2 种里逗号列表的**尾部常带 `key=value` 形式的内联参数**(如 `password=xxxx`、`tolerance=100`),要单独再切一层。

**行序。** 在 `[Rule]` 这类**有序 section** 里行序就是语义(首条命中规则生效);在 `[General]` 这类**无序 section** 里行序无所谓。文档模型必须保序。

**注释。** 整行注释以 `#`、`;` 或 `//` 开头;也支持**内联注释**,但有一条容易踩的词法规则:**分隔符前必须至少有一个空格**才算注释。也就是说 `password=ab#cd` 里的 `#` 是字面量,`dns-server = 8.8.8.8 # 注释` 里的 `#` 才是注释。这条规则必须在切分时精确实现,否则会把含 `#` 的密码、含 `//` 的 URL 切坏。

**伪指令(看着像注释,其实有语义)。** 以 `#!` 开头的若干种:
- `#!MANAGED-CONFIG <url> ...` —— 托管配置头(通常在文件最前面)。
- `#!include a.dconf, b.dconf` 或 `#!include https://.../managed.conf` —— 分离/链接 profile。
- `#!REQUIREMENT <表达式>` —— 行级条件,**可放行尾也可放行首**,不满足条件的行被当作禁用/注释。
- `#!IOS-ONLY` / `#!MACOS-ONLY` / `#!TVOS-ONLY` —— 上面的简写。
- 模块文件里还有 `#!name=`、`#!desc=` 等元信息头。

**REQUIREMENT 表达式是一门小语言**:变量有 `CORE_VERSION`、`SYSTEM`、`SYSTEM_VERSION`、`DEVICE_MODEL`、`LANGUAGE`;运算符有 `= == >= => <= =< > < != <> AND && OR || NOT ! BEGINSWITH CONTAINS ENDSWITH LIKE MATCHES`,字符串用单引号包,如 `SYSTEM=='macOS'`。健壮的库应该把它解析成 AST,并提供"给定环境求值"的能力。

把以上整理成一页"格式笔记"放进仓库(`docs/format.md`),边写边补,是非常值得的投入。

---

## 2. 工程骨架

```bash
cargo new --lib surgeon
```

`Cargo.toml` 的要点(crate 的"可发现性"靠 metadata):

```toml
[package]
name = "surgeon"
version = "0.0.0"            # 真正发布前一直留 0.x,API 没稳就别上 1.0
edition = "2021"
rust-version = "1.74"        # 明确 MSRV,并在 CI 里钉住
description = "A parser and serializer for the Surge proxy profile format"
keywords = ["surge", "proxy", "config", "parser", "ini"]
categories = ["parser-implementations", "config"]
license = "MIT OR Apache-2.0"
repository = "..."
readme = "README.md"

[dependencies]
indexmap = "2"               # 保序的 map,用于 section/键的顺序
thiserror = "2"              # 错误类型

[dependencies.serde]
version = "1"
optional = true              # serde 支持放在 feature 后面
features = ["derive"]

[dependencies.miette]
version = "7"
optional = true              # 漂亮的诊断输出,可选

[features]
default = []
serde = ["dep:serde"]
diagnostics = ["dep:miette"]
```

**依赖选择的理由**:`indexmap` 让你既能按名字查、又能保留插入顺序;`thiserror` 省掉手写 `Error` 样板;`serde`、`miette` 都藏在 feature 后,默认零额外依赖(库要尽量瘦)。**解析本身建议手写,不引重型解析框架**——理由见第 4 节。

模块布局(随项目长大再拆):

```
src/
  lib.rs          // 重导出 + crate 级文档
  error.rs        // ParseError / Span / 诊断
  document/       // 第一层:保真文档模型
    mod.rs        //   Profile / Section / Item / Entry
  lexer.rs        // 切行、切注释、识别 #! 指令
  parse.rs        // 文本 -> 文档模型
  typed/          // 第二层:类型化视图
    rule.rs
    proxy.rs
    group.rs
    general.rs
  requirement.rs  // REQUIREMENT 表达式的 AST + 求值
  ser.rs          // 文档/类型 -> 文本
tests/
  corpus/         // 真实配置语料(最重要的测试资产)
fuzz/             // cargo-fuzz 目标
```

---

## 3. 数据模型:两层

### 第一层 —— 保真文档模型

这是 `parse` 的直接产物,目标是**往返无损**:解出来再写回去,逐字节(或至少逐 token)一致。

```rust
/// 一份解析后的 Surge profile,保留 section 与行的顺序。
#[derive(Debug, Clone, Default)]
pub struct Profile {
    /// 第一个 [Section] 头之前的内容(如 #!MANAGED-CONFIG 头、文件顶部注释)。
    pub preamble: Vec<Item>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub name: SectionName,
    pub items: Vec<Item>,
    pub span: Span,
}

/// section 内的一行(或一段 trivia)。
#[derive(Debug, Clone)]
pub enum Item {
    Blank,
    Comment(String),
    Directive(Directive),   // #!include / #!REQUIREMENT(独占一行时) / ...
    Entry(Entry),           // 真正的配置行,尚未做类型解释
}

/// 一条尚未类型化的配置行,注释已剥离但原文可重建。
#[derive(Debug, Clone)]
pub struct Entry {
    /// `=` 左侧(代理名、组名、General 的 key);第 3 种行没有则为 None。
    pub key: Option<String>,
    /// `=` 右侧 / 位置参数串(已去内联注释)。
    pub value: String,
    pub inline_comment: Option<String>,
    /// 行首或行尾的 #!REQUIREMENT(附着在这一行上)。
    pub requirement: Option<Requirement>,
    pub span: Span,
}
```

`SectionName` 用**带 `Other` 兜底 + `#[non_exhaustive]`** 的 enum——这样将来 Surge 新增 section 既不会让你的解析器崩,也不会成为你库的破坏性变更:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SectionName {
    General, Replica, Proxy, ProxyGroup, Rule, Host,
    UrlRewrite, HeaderRewrite, BodyRewrite, Mitm, Script,
    Other(String),   // 不认识的 section 名,原样保留
}
```

### 第二层 —— 类型化视图

按需从第一层构建。**关键同样是 `#[non_exhaustive]` + 兜底变体**,把"前向兼容"焊死在类型系统里:

```rust
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Rule {
    DomainSuffix { value: String, policy: String, options: RuleOptions },
    Domain       { value: String, policy: String, options: RuleOptions },
    GeoIp        { code: String,  policy: String, options: RuleOptions },
    Final        { policy: String, options: RuleOptions },
    /// 尚未建模的规则类型——原样保留 token,绝不丢弃。
    Other { kind: String, args: Vec<String> },
}
```

`ProxyDecl`、`ProxyGroup`(`select` / `url-test` / `fallback` / `load-balance` / `smart` ...)同理:已知的给结构化字段,未知的进 `Other`,内联参数统一收进一个保序的 `params: IndexMap<String, String>`。

> v1 完全可以**只做第一层(无损解析+往返)**就先发 0.1,定位为"解析并保真编辑 Surge 配置";类型层作为后续里程碑逐 section 补齐。

---

## 4. 解析策略

**为什么手写、而不是上 `pest`/`nom`/`winnow`?** 因为这个格式是**按行**组织的,顶层结构(分段、归行)极其简单,真正的语法局部性在"单行内"。手写一个"按行扫描 + 按 section 分派"的解析器,能让你:① 轻松保序保注释(无损往返);② 给出带行号的好错误;③ 对未知内容宽容。框架反而会在"保真"和"宽容"上给你添乱。

折中建议:**整体手写,单行里复杂的值语法(如 REQUIREMENT 表达式)可以局部用 `winnow` 这类组合子**——但主干别交出去。`logos` 适合做词法,但这里行级切分手写也就几十行,未必值得引依赖。

**管线:**

```rust
pub fn parse(input: &str) -> Result<Profile, ParseError> {
    let mut profile = Profile::default();
    let mut current: Option<Section> = None;

    for (idx, raw) in input.lines().enumerate() {
        let line_no = idx + 1;                 // 行号从 1 起,留给错误信息
        match classify_line(raw) {
            LineKind::Blank        => push(&mut profile, &mut current, Item::Blank),
            LineKind::Comment(c)   => push(&mut profile, &mut current, Item::Comment(c)),
            LineKind::Directive(d) => push(&mut profile, &mut current, Item::Directive(d)),
            LineKind::SectionHeader(name) => {
                if let Some(sec) = current.take() { profile.sections.push(sec); }
                current = Some(Section::new(name, line_no));
            }
            LineKind::Entry(entry) => push(&mut profile, &mut current, Item::Entry(entry)),
        }
    }
    if let Some(sec) = current.take() { profile.sections.push(sec); }
    Ok(profile)
}
```

`classify_line` 是核心,**判定顺序很重要**:先看是不是 `#!` 指令(它长得像注释但不是),再看整行注释,再看 `[...]` 头,最后才当内容行处理。

切内容行时按部就班:① **先剥内联注释**(严格执行"分隔符前要有空格"那条规则,且要尊重引号);② 若含顶层 `=` 则按第一个 `=` 切出 `key` / `value`;③ value 内的逗号列表在**进入类型层时**再切(切时要尊重引号和转义,别被 base64、URL 里的逗号坑到);④ 列表尾部的 `k=v` 内联参数单独收集。

**必须正面处理的边界情况**(直接写进测试):

- value 里出现 `=`、`,`、`#`、`:`(URL、base64 密码、`server:port`)。
- 引号包裹的值;前后空白的裁剪。
- `\r\n` 与 BOM。
- 空 section、文件无尾换行。
- **重复的 section 头**:实践中按出现顺序合并(append),别后者覆盖前者。
- 行首 / 行尾两种 `#!REQUIREMENT` 写法都要认。

---

## 5. 错误处理与诊断

用 `thiserror` 定义错误,**每个变体都带 span(行/列)**:

```rust
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("第 {line} 行:section 头格式错误")]
    BadSectionHeader { line: usize },
    #[error("第 {line} 行:期望 `key = value`")]
    ExpectedKeyValue { line: usize },
    #[error("第 {line} 行:REQUIREMENT 表达式无法解析")]
    BadRequirement { line: usize, source: RequirementError },
    // ...
}
```

**严格 vs 宽容,两种模式都给。** 推荐默认宽容:结构层尽量不硬失败,把无法类型化的行**留作 `Entry`/`Other`**;类型化时遇到坏行,**收集成 `Vec<Warning>` 而不是中断**,这样"一条规则写错"不至于让整份配置解析失败。

```rust
pub fn parse(input: &str) -> Result<Profile, ParseError>;        // 结构层,极少失败
pub fn parse_lenient(input: &str) -> (Profile, Vec<Warning>);    // 永不失败,问题进 warnings
```

`diagnostics` feature 打开时,为错误实现 `miette::Diagnostic`,带上源码片段做高亮——开发者体验立刻上一个台阶。

---

## 6. 序列化(写回)

- **从文档层 `Display`** = 无损还原(前提是你把空行、注释、原始 trivia 都留住了)。
- **从类型层渲染** = 规范化格式(会丢掉原文的空白/注释,但产出整洁)。
- 守住**往返不变式**:`parse(serialize(parse(x))) == parse(x)`,把它做成属性测试。
- 提供 builder 风格 API 以编程方式构造 profile(`Profile::builder()...` 或在各类型上加 `push_rule` / `add_proxy`)。

---

## 7. 公共 API

```rust
// 解析
Profile::parse(s: &str) -> Result<Profile, ParseError>
Profile::parse_lenient(s: &str) -> (Profile, Vec<Warning>)

// 访问(类型视图按需构建)
profile.general() -> GeneralView<'_>
profile.proxies() -> impl Iterator<Item = ProxyDecl>
profile.rules()   -> impl Iterator<Item = Rule>
profile.section(SectionName::Rule) -> Option<&Section>

// 编辑 + 写回
profile.to_string()        // Display
// builder / 各类 push 方法

// 可选
#[cfg(feature = "serde")]   // 值类型实现 Serialize/Deserialize
```

**API 设计纪律**(对一个想长期维护的库尤其重要):
- 遵循官方 [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)(常用 trait 都实现、命名一致等)。
- 所有"会随 Surge 演进而增长"的 enum(section 名、规则类型、代理类型、组类型)统统 `#[non_exhaustive]` 且保留 `Other` 兜底——这是你未来不破坏 semver 的核心保障。
- 把 `#!include`/远程引用做成**显式、可选**的解析步骤(`profile.resolve_includes(&mut loader)`),loader 由调用方提供,库自身不碰文件系统和网络。

---

## 8. 测试

按价值从高到低:

- **语料测试(最重要)。** `tests/corpus/` 里堆真实配置(公开 gist、仓库、脱敏后的自有配置),断言每个都能 `parse` 且能往返。格式没规范,语料就是你的事实规范。
- **往返属性测试。** 用 `proptest` 生成 profile → 序列化 → 解析,断言等价。
- **快照测试。** 用 `insta` 固化解析结果,改动时一眼看出差异。
- **按 section 的单元测试。** 每种行语法、每条边界情况(第 4 节那张清单)各来一组。
- **模糊测试。** `cargo-fuzz` + `arbitrary`,目标只有一个铁律:**`parse` 永不 panic**(最多返回错误)。这能逼出一大批切分边界 bug。
- **文档测试。** rustdoc 里的示例同时当测试跑,保证文档不腐烂。

---

## 9. 文档、CI 与发布

- **文档**:`#![deny(missing_docs)]`;crate 顶部写一段"什么是 Surge profile + 两层模型怎么用"的导言;每个公开类型配可运行的例子。
- **README**:开头就是 30 秒能跑通的 quickstart + 一个真实例子。
- **CI(GitHub Actions)**:`cargo fmt --check`、`cargo clippy -- -D warnings`、在 stable 和 MSRV 两个工具链上跑测试、`cargo-deny` 查许可证。库里大概率**没有 `unsafe`**,这点本身就是卖点,在 README 里写明 `#![forbid(unsafe_code)]`。
- **版本**:发布前长期留在 `0.x`;维护 `CHANGELOG.md`(keep-a-changelog 风格);靠 `#[non_exhaustive]` 给自己留 semver 余地。
- **发布到 crates.io**:`cargo publish --dry-run` 先验,文档由 docs.rs 自动构建。注意 crates.io 把连字符/下划线视作等价——`surgeon` 这种单词名没这个烦恼。

---

## 10. 建议的推进顺序(里程碑)

- **M0 — 语料 + 格式笔记。** 先收 20~50 份真实配置,边读边把第 1 节那页笔记补全。
- **M1 — 词法 + 文档模型 + 无损往返。** 只到第一层。**这一步本身就能发 0.1**("解析并保真编辑 Surge 配置")。
- **M2 — 类型层主力四件套。** `General`、`Proxy`、`Proxy Group`、`Rule`,其余进 `Other`。
- **M3 — 注释/内联注释/REQUIREMENT/include 指令。** 含 REQUIREMENT 表达式的 AST 与求值。
- **M4 — 从类型层序列化 + builder API。**
- **M5 — serde + 诊断 + 模糊测试加固。**
- **M6 — 1.0。** 锁定 API、写明稳定性承诺。

---

## 值得先读的同类实现

- **`toml` 与 `toml_edit`** —— "保真文档层 + 类型视图"这套架构最好的范本,直接照着学。
- **`rust-ini` / `serde_ini` / `configparser`** —— 看基础 INI 怎么切、它们在哪些地方因为太简单而不够用(正好是你要补的)。
- **`winnow` / `nom` 文档** —— 即便主干手写,单行复杂值语法用得上。
- **nginx / ssh\_config 这类"指令式配置"的解析器** —— 和 Surge 的逗号位置参数行思路相近,可借鉴它们对未知指令的宽容策略。

一句话总结整套思路:**先做一个永不崩、能原样吐回去的文档层,再在上面长出宽容的类型层,用真实语料而不是假想规范来定义"正确"。**
