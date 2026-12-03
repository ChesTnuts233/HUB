来源：后端提供的冻结 DesktopBridge API / serde_json 生产序列化结果，producer 代码索引 77C6DB2F…；原样字节复制，测试不依赖临时 target 路径。

- snapshot-offline.json — native offline；SHA-256 2FAE3F30B9FCFB6F2B7E0C2E6702874AAD3C264D13810888AFDB3ADDA576DBD0
- snapshot-connected-initial.json — native connected initial；SHA-256 BF1D36D432F258D41DC2C71B779ACA4E684D17AE957F42F5389839D990C51743
- snapshot-connected-observed.json — native connected observed；SHA-256 B75E0A3EC30EC05CBF3E3F6722FF80C3911474ECE4B66A49643B27F0FFDEC513

这些仅验证生产快照 JSON 到前端 parser 的映射，不代表 SQLite 持久化、桌面 UI、OS 存储或 iframe 动态验收。
