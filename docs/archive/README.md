# 历史归档文档说明（Archived Historical Specs）

本目录存放 `logic-wood-puzzle` 早期阶段（实物概念期、`v0.1` 单品期与 `v0.2` 暗木原型期）的历史规格与设计文档，**仅作历史溯源参考，不再作为当前研发与验收依据**。

从 **v0.3「Sunlit Craft Workshop（阳光手作益智木盒）」** 起，全项目产品定位、视觉令牌、音频与素材政策、工艺 Meta 规则、分期路线图及四屏实机验收门禁均统一收归单一权威规格：

- 唯一权威主规格：[`../MASTER-SPEC.md`](../MASTER-SPEC.md)
- 当前架构与用户手册（随版本同步维护）：[`../design-collection.md`](../design-collection.md)、[`../user-guide.md`](../user-guide.md)

## 归档清单与替代原因

| 归档文件 | 历史范围 | 被替代原因 |
| :--- | :--- | :--- |
| [`product-spec.md`](product-spec.md) | 实体木质 6×11 拼图玩具制造 BOM、公差与包装清单 | 属于硬件实体玩具方案，早于多游戏桌面软件合集；其中「榉木浅原木 + 莫兰迪水性漆 + 造型图纸」理念已吸收并数字化至 `MASTER-SPEC.md` |
| [`requirements.md`](requirements.md) | `v0.1` 铺块拼图单品需求（含早期 Liquid Glass §11.5、正弦波音效 §14.5、5 页文字教程 §19） | 单品期旧基线，视觉、音频、教程与合集范围均已过时 |
| [`design.md`](design.md) | `v0.1` 平面目录（`src/block.rs` / `src/game/*`）与 Liquid Glass 架构 | 已被合集分层架构（`src/{core,games,meta,ui}`）及 `design-collection.md` 取代 |
| [`visual-system.md`](visual-system.md) | `v0.2` 暗木工坊（`#3A2318` → `#2A160B`）与「零外部素材」视觉规格 | 暗底导致低龄压抑且易与默认 `iced` 控件冲突；已被 `MASTER-SPEC.md` §2（默认 `Sunlit` 日光工坊 + 可选 `Walnut` 夜间模式）与 §3（允许内嵌轻量化 WAV/SVG）取代 |
| [`visual-tiling-reskin.md`](visual-tiling-reskin.md) | `v0.2` 铺块重皮实现清单（原 §15 勾选 `[x]` 与实机存在多处出入） | 实机未落地木质按钮、板缝、圆角面板、托盘凹槽与去噪点，且以暗木方案为准；验收规则已被 `MASTER-SPEC.md` §6 四屏实机门禁取代 |
| [`meta-layer-spec.md`](meta-layer-spec.md) | `v0.2` Phase A–C 经济系统（木币卡提示、EXP/Lv.0、每日连签） | 离线单机合集引入 F2P 摩擦有损内在解谜乐趣；已被 `MASTER-SPEC.md` §4「免费渐进三步提示 + 工坊印章册 + 桌面材质解锁」取代（旧 `profile.json` 字段仍通过 `#[serde(default)]` 无损兼容） |
| [`requirements-collection.md`](requirements-collection.md) | `v0.2` 合集增量需求汇总 | 规则碎片化且部分条目（单局档位、木币收费、无外部素材）与 v0.3 冲突；完整收编并更新至 `MASTER-SPEC.md` |
