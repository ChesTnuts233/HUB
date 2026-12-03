# Plan08 原生 catalog 状态 fixtures

本目录五个 JSON 是从 `D:/HUB/target/test-tmp/plan08-catalog-state-fixtures-20261115-2f058a91/` 逐字节复制的 DesktopBridge `catalog.get` 原始响应。生成路径为 `execute_request → drain → catalog.get → serde_json`，未改写响应或合成包装层；Node 测试通过生产 `TauriHubProvider.getCatalog()` 和严格 parser 读取。

| 文件 | 真实状态 | SHA256 |
| --- | --- | --- |
| `A-not-refreshed.json` | not-refreshed，stale，0候选 | `08CD8F392B489462687BF7E450CCB4B1605B234D345B665A73F1735ADEDD9B83` |
| `B-ready-candidate.json` | ready，fresh，1.2.3候选可安装 | `9AED449277AD0A7235893B74E44E01C289C5832CBCF287B9A7E1652CBC684B44` |
| `C-first-error.json` | 首次刷新失败，source_unavailable，无成功观察、0候选 | `FB3A9422DDCC74A660EB4E3D40644D99D0C62A75EE8A2A233F737C495343AC62` |
| `D-ready-empty.json` | ready，fresh，成功空目录 | `49B1EAC14740450D5F14EF20AA42F867964E9EFAFF357039325F2A0CF81834BA` |
| `E-error-retained-candidate.json` | 先前ready后刷新失败；保留旧候选但stale且不可安装 | `78FE84C38C0C35941D5236F0DC95925D52EF5DB262D50A0F302B97389736255B` |

来源说明及非秘密收据SHA256：`fixture-receipt.json` 为 `137E5DBBDE776BB5DD6D9C2309B88402AF2F678A1D07E0213C9E8A26C90933B0`，`producer.rs` 为 `BFAEE34D2BF51171621E640769C4393717A56494AAFB07B21D9CC3464BEBAD09`。详细生成方式、event flattening规则与限制见交付README。该五态 API 调用使用本机已有的Rust工具链和本地源；README也记录了更早的工具链代理尝试失败，因此**不将整个fixture制作过程宣称为全程离线**。本目录只包含五个原始JSON和本provenance，不包含请求/回执之外的home、endpoint、缓存或环境文件。
