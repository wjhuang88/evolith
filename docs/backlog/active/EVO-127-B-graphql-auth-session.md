# EVO-127-B — Auth/session GraphQL migration

- **父 Epic**：[EVO-127](EVO-127-graphql-application-api-migration.md)
- **类型**：Product/API Security Story
- **优先级**：P0
- **状态**：In Progress / Iteration 071（stale session recovery slice; Story 尚未 Done）
- **GitHub Issue**：[#28](https://github.com/wjhuang88/evolith/issues/28)
- **依赖或阻塞**：EVO-127-A 已由 PR #37、merge `3b864039` 完成；当前无硬依赖阻塞
- **影响范围**：backend / frontend / security / docs

## 目标

把 login/register/refresh/logout/password/email/invitation 等浏览器 auth/session 交互迁到 GraphQL，保持 cookie/JWT/CSRF/Bearer 语义。

## 本轮实施切片（Iteration 071）

- 先建立只读 `currentSession` claim projection：已验证 principal -> user/tenant/role；匿名 -> `null`。本字段不返回 token、cookie、password 或 API key material，也不冒充包含 email/username 的 persisted `/auth/me`。
- 复用既有 `CurrentUser` 和 optional-auth middleware，绝不在 resolver 解析原始 credentials，绝不引入第二套 auth 规则；invalid supplied credential 继续 fail closed。
- 后续同 Story 依次处理 domain auth service extraction、login/register/refresh/logout 的 cookie/CSRF response boundary、password/email/invitation 与 frontend typed GraphQL/E2E cutover。Stage 1 合并不代表本 Story Done。

## 第二只读切片（PR following #38）

- `viewer` 读取持久化用户 Profile，字段 parity 对齐原 `GET /api/v1/auth/me`，但暂不迁移 frontend consumer。
- 查询必须有经过现有 middleware 验证的 principal；tenant claim 与 persisted user tenant 不一致拒绝；无效 Bearer/API Key 继续在 transport fail closed。
- 实际 HTTP 集成测试覆盖注册获得真实 JWT、Bearer viewer 成功、匿名缺凭证、无效 Bearer、跨租户 claims 拒绝。成功仅证明 read model；cookie/mutation/browser parity 仍属本 Story 剩余工作。
- PR #38 first slice 在 exact-head `ci #310` + durability `#148` 全绿后已 merge `ba66e867b4f8ed12dba68bfe95908178d85582d8`；本 Story 未关闭。

## 第三切片：transport-independent login service extraction

- PR #39 persisted `viewer` 已由 exact-head `ci #313` 和 durability `#150` 通过后 merge `856673d412986d68bdb284a574258fb85d9136d8`。完整 EVO-127-B 尚未完成。
- 从 REST 登录 handler 提取密码查验、JWT 签发、用户及租户响应结果计算到 `service-auth::LoginService`，使用现有 `UserRepository` / `TenantRepository` / `Argon2Hasher` / `JwtHandler`；不创建第二套认证存储或新 token 规则。
- REST handler 保留输入校验、HTTP 状态及 JWT/CSRF Cookie 赋值，沿用原 `SameSite=Lax`、`Secure` 环境逻辑、`HttpOnly`、`Path=/` 与 `Max-Age`。登录成功与错误密码的 Cookie 正负向集成测试锁定契约。
- 此步骤仅为后续 GraphQL `login` mutation 准备共用的认证服务；未引入新的 GraphQL 字段，也不影响 frontend 或 REST 登陆路径。后续需要单独实现 GraphQL Set-Cookie transport、过期 cookie recovery 和 browser E2E 才能切换。

## 第四切片：GraphQL `login`（父切片：shared LoginService）

- 在第三切片 `service-auth::LoginService` 基础上增加 `login(email,password)` GraphQL mutation，复用同一查人、密码校验、JWT 签发与 tenant 回填逻辑，不复制 REST 登录业务规则。
- HTTP 层复用 JWT/CSRF cookie builder；mutation resolver 仅暂存 cookie 写入意图，整个 GraphQL 响应无错误时才写入。每个 HTTP GraphQL 请求仅允许一次 login 尝试（防 mutation aliases 放大 Argon2 计算，错误码 `LOGIN_ALREADY_ATTEMPTED`）。登录尝试返回 `Cache-Control: no-store`；多别名部分成功后再失败时清除整个 partial data 中已签发的 JWT，并禁止 Set-Cookie。返回 JWT 仅为旧 frontend token 兼容，`expiresAt` 以 epoch seconds 字符串表达，不可缓存/记录。
- 集成测试锁定真实 REST 注册 → GraphQL login → Bearer viewer；HTTP Set-Cookie 两项属性、无效 credentials、参数校验错误、已有 session 无 CSRF、stale cookie / invalid Bearer fail closed。
- **阻塞浏览器切换的残余**：无效/过期但仍存在的 browser JWT cookie 会被可选认证中间件提前拒绝，暂不迁移 frontend login；后续另立受限 recovery 方案并以负向 E2E 验证。register/refresh/logout/password/email/invitation mutations 亦未完。

## 第五切片：失效浏览器会话恢复

- PR #40 已合并 `56f613726134abfd9160ea3db439d9c4596cf0b7`（CI #317 / durability #153、main CI #329 success）；PR #41 已合并 `cec796c32749efc23e47b0b4e9b3881fd19ef6c7`（exact-head CI #330 / durability #165 success）。
- 对仅携带 JWT Cookie 且无显式 Authorization/X-API-Key 的 `POST /graphql`，如果 JWT 无效或已过期，则认证层返回 401 `SESSION_COOKIE_CLEARED` 并清除 JWT/CSRF Cookies；原请求绝不执行 resolver。第二次独立无凭证登录请求才可进入公开 mutation。
- 不放宽有效 Cookie 的 CSRF 验证，不对显式 Bearer/API Key 失败清除 Cookie，不自动重试任意 mutation。清理响应禁止缓存；JWT Cookie 保留 httpOnly，生产 Secure，原路径和 SameSite。
- 新增签名过期及畸形 JWT、无 CSRF 有效会话、显式认证失败隔离、正常 CSRF 与清理后独立登录的集成测试及生产 Cookie 属性测试。待 exact-head CI/durability。
- 剩余：前端消化 401 恢复信号并清除本地旧凭证、防止重试循环；register/refresh/logout/password/email/invitation mutations、typed frontend 与浏览器 E2E。EVO-127-B 保持 In Progress。

## BDD / Security acceptance

1. Given 无凭证的匿名调用者；When 查询 `currentSession`；Then 只得到 `null`，不泄露 identity/credential。
2. Given 合法已解析的 JWT/API Key principal；When 查询 `currentSession`；Then 只返回该 caller 自己的 userId/tenantId/role/tenantRole，不跨租户读取或暴露存储内部字段。
3. Given 请求提供无效/过期凭证；When 访问受保护 GraphQL auth/session 路径；Then 认证层拒绝，而不是静默降级 anonymous；错误码稳定。
4. Given 无已有 session cookie 的新用户；When 调用公开 login/register mutation；Then 不被旧 CSRF state 阻断。已有 session cookie 时须通过 double-submit CSRF。
5. Given browser 完成 login/register/refresh/logout；When 状态/Token 过期或 refresh 失败；Then cookie 与 UI 状态一致且不进入 refresh loop，已迁移的前端 auth 调用不再访问 REST。

## 安全威胁模型

| 项目 | 内容 |
|------|------|
| 受保护资产 | JWT/httpOnly session、CSRF token、API Key、user/tenant/role、password/reset/verification token |
| 调用者 | Anonymous、Browser cookie session、Bearer JWT、API Key、Tenant Member/Admin/Owner |
| 入口/信任边界 | Browser/Client → Actix optional auth + CSRF + rate limit → GraphQL resolver → auth services/repos |
| 失败模式 | 身份降级、跨租户 claims 泄露、CSRF 绕过、cookie 属性漂移、refresh loop、credential/log 泄露 |
| 安全默认 | invalid supplied credential fail closed；匿名只返回 null；只返回必要 claims；cookie mutations 不绕过 CSRF |
| 验证证据 | GraphQL schema negative tests、既有 GraphQL transport security tests、后续 browser E2E / exact-head CI |

## Acceptance

- Browser login/register/refresh/logout E2E 通过；失败 refresh 不循环。
- Public auth mutation 无既有 session cookie 时可用；cookie session 请求维持 CSRF。
- stable auth error codes 进入 GraphQL `extensions.code`。
- frontend auth flows 不再调用 `/api/v1/auth/*`。

## 本轮验证与残余归口

- 新 schema field + tests 以本 Story/Iteration 071 的 exact-head `ci` + `data-durability-container` 为准；不能以静态审阅替代编译与 schema drift gate。
- 全量 Auth mutation、cookie response、persisted viewer profile、typed frontend operations 和 browser E2E 未完成前，本 Story 保持 In Progress，REST auth 兼容入口不删除；最终 REST retirement 归 EVO-127-G。

## 不做

Tenant admin、repo、MCP/protocol endpoints。
