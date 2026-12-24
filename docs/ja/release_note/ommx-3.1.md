# OMMX Python SDK 3.1.x

## Unreleased

## 3.1.1

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.1.1-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.1.1)

### ⚡ 大規模モデルに制約を 1 本ずつ追加する処理を高速化 ([#1489](https://github.com/Jij-Inc/ommx/pull/1489))

{meth}`ommx.Instance.add_constraint` と {meth}`ommx.ParametricInstance.add_constraint` は、
追加する制約が参照する ID だけを検証します。ループで制約を追加するときに、
宣言済みの ID を毎回すべて集め直す必要がなくなりました。

### ⚡ 疎な不等式への整数スラック変数の導入を高速化 ([#1488](https://github.com/Jij-Inc/ommx/pull/1488))

{meth}`~ommx.Instance.to_qubo` や {meth}`~ommx.Instance.to_hubo` で整数スラック変数を導入するとき、
各不等式が参照する変数だけを対象に、種類と上下限を調べるようになりました。
Indicator 制約から生成した不等式にも適用されます。

### ⚡ 疎な Indicator 制約の Big-M 変換を高速化 ([#1487](https://github.com/Jij-Inc/ommx/pull/1487))

{meth}`~ommx.Instance.convert_all_indicators_to_constraints` は、
各 Indicator 制約の本体に現れる変数の上下限だけを取得します。
Big-M の値と生成される制約は変わりません。

## 3.1.0

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.1.0-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.1.0)

### 🛠 ⚠ OCI レジストリへの大容量アップロードの修正と認証条件の変更 ([#1481](https://github.com/Jij-Inc/ommx/pull/1481))

**セルフホストのレジストリを使う場合**は、更新前にレジストリとトークン発行元の
URL を確認してください。スキーム、ホスト、ポートのいずれかが異なると、認証情報が正しくても
3.0 で成功していた push や pull が失敗することがあります。
OMMX は[信頼するトークン発行元の指定にまだ対応していません](https://github.com/Jij-Inc/ommx/issues/1482)。
標準 HTTPS ポートの `registry.gitlab.com` では、OMMX は `https://gitlab.com` を信頼します。

Google Artifact Registry に 4 MiB を超えるレイヤーをアップロードできない問題を修正しました。
SDK と CLI はすべての OCI レジストリで、未登録の各 blob を 1 回の `PUT` で送信します。
プロキシを使う場合は、最大の blob と同じサイズのリクエストボディを許可してください。

リモートの Artifact を参照する際、トークン発行元が HTTP 403 を返すと
{class}`~ommx.artifact.RemoteArtifactAuthorizationError`、HTTP 5xx を返すと
{class}`~ommx.artifact.RemoteArtifactTransportError` が発生します。

### 🛠 ⚠ 部分評価の時点で実行不能を検出 ([#1470](https://github.com/Jij-Inc/ommx/pull/1470))

3.0 では実行不能な部分問題を返していた場合に、{meth}`~ommx.Instance.partial_evaluate` が
{class}`~ommx.InfeasibleDetected` を送出することがあります。変数を固定する時点で
この例外を捕捉してください。`explain()` で、矛盾が生じた制約や変数と、
トレースバックで省略された分を含む伝播の全過程を確認できます。

```python
import ommx

instance = ommx.Instance.minimize()
x = instance.new_binary("x")
instance.add_constraint(x == 1)
try:
    instance.partial_evaluate({x.id: 0})
except ommx.InfeasibleDetected as error:
    print(error.explain())
```

実行不能と判定されるのは、指定した値と伝播で決まった値をすべて固定した後の部分問題です。
例えば、下限が 1 の変数が SOS1 制約の伝播で 0 に固定されると、`InfeasibleDetected` が
発生します。呼び出し側が直接 0 を指定した場合は、引き続き `ValueError` が発生します。

### 🛠 SOS1 の構成変数をゼロの許容誤差内の値に固定可能に ([#1464](https://github.com/Jij-Inc/ommx/pull/1464))

`atol=1e-6` のとき、`SOS1(z, w)` の連続変数 `z` を `5e-7` に固定しても、
`w` は定義域内の任意の値を取れます。部分評価では `z` をアクティブな SOS1 制約から外し、
他の式への代入には固定値をそのまま使います。違反量は小さくなることがあります。
元の違反量を調べる場合や許容誤差を小さくして判定する場合は、元のインスタンスを評価してください。

### 🛠 ⚠ Indicator から生成した通常制約の ID を記録 ([#1465](https://github.com/Jij-Inc/ommx/pull/1465))

部分評価で Indicator のトリガー条件が成立し、本体が通常制約に変換されると、
非アクティブになった Indicator の `inactive_reason_parameters["constraint_id"]` から
新しい制約の ID を文字列で取得できます。

部分評価で非アクティブになった Indicator、OneHot、SOS1 の `inactive_reason` が
`ommx.Instance.partial_evaluate.unit_propagation` から `ommx.Instance.partial_evaluate` に
変わりました。文字列の完全一致で判定している場合は条件を更新してください。
3.0 で保存したインスタンスも読み込む場合は、新旧両方の理由文字列を受け入れ、
`"constraint_id"` がない場合にも対応してください。

### 🆕 インストール済みの Python SDK のバージョンを取得 ([#1461](https://github.com/Jij-Inc/ommx/pull/1461))

`ommx.__version__` で、インストール済みの Python パッケージのバージョンを取得できます。
Rust SDK のバージョンは独立して管理されます。

```python
import ommx

print(ommx.__version__)
```
