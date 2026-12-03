# csp-format で仕事をするときの決まり（AI エージェント向け）

CLIP STUDIO PAINT（CSP）の `.clip` / `.cmc` を解析し尽くし、検証し、再現できるライブラリです。
CSP の形式の知識（仕様・解析・検証）の正本はここだけです。name-studio は API（Rust）を使い、csp-name-splitter は自前の Python の読み取りのまま形式の文書（`docs/spec/`）を参照します。

## まず読む: 要求定義書

- [docs/requirements.md](docs/requirements.md) — このリポジトリの要求（0 章で上位要求と下位要求、5・6 章が要求仕様、9 章がトレーサビリティ）
- プロジェクト全体の目的・上位要求・制約・進め方の正本: name-studio の [docs/requirements/README.md](https://github.com/nanikasheila/name-studio/blob/main/docs/requirements/README.md)
- CSP のほかのファイル（サブツールなど）: [docs/assets/requirements.md](docs/assets/requirements.md)

要求を変える・足すときは、先に要求定義書を直し、同じ PR に入れます。

## とくに守ること

- 入力は読むだけ。作品はリポジトリに入れない。コーパス由来の報告に作品の中身を含めない（3 章 C1・C2、N6）。
- 仕様の記述ごとに確度（確認済み・推測・未解明）と根拠を付ける（3 章 C3）。
- CSP の判定が最終的な正解。書いたファイルは PC の CSP で開いて確かめ、`docs/validation/` に残す（3 章 C4）。
- ライセンスは MIT。依存は SQLite・zlib・PNG に絞る（N4・N7）。
- 公開 API を変えたら、使う側（name-studio の `Cargo.toml` の rev）への影響を Issue か PR に書く。

## 確かめ方

[README.md](README.md) と [docs/releasing.md](docs/releasing.md) を見る。CI は `cargo test`・`cargo clippy`・Python のテスト。
