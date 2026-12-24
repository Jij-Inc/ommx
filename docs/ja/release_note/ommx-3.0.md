# OMMX Python SDK 3.0.x

## Unreleased

### 🛠 置換後の最適性の引き継ぎを保守的に判定 ([#1368](https://github.com/Jij-Inc/ommx/pull/1368))

{meth}`~ommx.Instance.substitute` と {meth}`~ommx.ParametricInstance.substitute`
では、既定で空でない置換が成功すると、その呼び出しで新たに保持したものも含め、出力用目的関数の
`preserves_optimality` を `False` に設定します。離散変数の復元時に値が丸められ、
目的値の順位が逆転する場合があるため、この出力用目的関数に対する
{meth}`~ommx.Instance.map_active_optimality` は `Optimality.Unspecified` を返します。
目的関数の式と最小化・最大化の向きは保持します。この保守的な規則は単純な変数の
置き換えにも適用されます。

呼び出し側で順位の保存を保証できる場合は、
`substitute(assignments, assume_preserves_optimality=True)` を指定できます。
これは呼び出し側による表明であり、OMMXが検証するものではありません。
使用する評価許容誤差での離散値の丸めを含む復元処理まで保証の対象です。
`ParametricInstance` では、結果を使用するすべてのパラメータ値について成り立つ必要があります。
保証は `previous_guarantee and assume_preserves_optimality` で合成し、新たに保持する
出力用目的関数の `previous_guarantee` は `True` として扱います。
今回の置換への表明で、以前に失われた保証を復活させることはできません。

空の置換は何も変更しません。組み込みの `log_encode` と `unary_encode` は
それぞれの保証を維持しますが、すでに `False` になったフラグを戻すことはありません。
汎用の置換は引き続き代数的な操作であり、同値性が必要な場合の保証は呼び出し側の責任です。

## 3.0.1

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.1-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.1)

### 🛠 Python 3.15 での重複 `Py_tp_repr` スロット警告を解消 ([#1450](https://github.com/Jij-Inc/ommx/pull/1450))

列挙型（`DecisionVariableRole`、`Sense`、`Equality`、`Optimality`、`Relaxation`）の重複していた `__repr__` 定義を削除し、Python 3.15 で `ommx` をインポートした際の `Py_tp_repr` スロット重複に関する非推奨警告を解消しました。`repr()` の出力は変わりません。

## 3.0.0

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0)

Python SDK と HiGHS、OpenJij、PySCIPOpt、Python-MIP の各アダプターは
バージョン `3.0.0` です。SDK の利用には Python 3.11 以降が必要です。

2.x から更新する場合は、[v2 から v3 への移行ガイド](../migration/python_sdk_v2_to_v3.md)を参照してください。

### 🛠 MILP アダプターで二値変数の境界を保持 ([#1427](https://github.com/Jij-Inc/ommx/pull/1427))

HiGHS、PySCIPOpt、Python-MIP で、上下限によって 0 または 1 に固定した二値変数が、
求解時に逆の値を取る問題を修正しました。Python-MIP のモデルを
`model_to_instance()` で読み込む場合も、この上下限を保持します。

### 🛠 マッピングから Samples を作るときにサンプル ID を保持 ([#1415](https://github.com/Jij-Inc/ommx/pull/1415))

`Samples` に `collections.UserDict` などのマッピングを渡せます。
例えば `Samples(UserDict({7: {0: 37}}))` は、サンプル 7 の変数 0 に値 37 を割り当てます。
変数 ID から数値への空でないマッピングを渡した場合は、サンプル ID が 0 の候補を 1 件作ります。

### 🛠 変数 ID 順に状態の値を取得 ([#1412](https://github.com/Jij-Inc/ommx/pull/1412))

`State.keys()`、`values()`、`items()` と状態の表示順を、変数 ID の昇順に統一しました。
`solution.state` からキーと値を別々に取得しても、同じ位置のキーと値が対応します。

### 🛠 `Instance.substitute` で未登録の変数 ID を検出 ([#1414](https://github.com/Jij-Inc/ommx/pull/1414))

置換対象の変数と置換式で参照する変数は、あらかじめ同じインスタンスに登録してください。
未登録の ID があると `ValueError` が発生します。元のインスタンスは変更されず、
引き続き状態を生成・評価できます。

### 🛠 制約のメソッドチェーンで同じオブジェクトを返す ([#1406](https://github.com/Jij-Inc/ommx/pull/1406))

単独の `Constraint`、`IndicatorConstraint`、`OneHotConstraint`、
`Sos1Constraint` のメタデータ setter が、同じ Python オブジェクトを返すように
なりました。`c.set_name("limit").set_subscripts([1])` の返り値を代入しなくても、
両方の変更が `c` に反映されます。`Constraint` のメタデータ追加メソッドと
`partial_evaluate()` も同様に修正しました。

### 🛠 無限区間や大きな変数定義域でのテスト用状態生成を修正 ([#1403](https://github.com/Jij-Inc/ommx/pull/1403))

`Instance.random_state` と `random_samples` は、solver adapterも利用できる
テスト・デバッグ用の公開APIとして維持します。区間の端点が `[-100, 100]` や
`i64` の範囲を超えていても、変数の定義域に属する有限値を生成します。
無限区間では、定義域内で0に最も近い点を中心とする半径
`unbounded_sampling_radius = 100` の範囲と、定義域との共通部分を使います。
有限区間にはこの半径による制限を適用しません。
境界との差がoverflowする値は、OMMXの定義域検証に合わせて生成範囲から除きます。
空区間によるpanicと、それに伴って同じ `Rng` が利用不能になる問題を修正しました。

一様分布、バージョン間での生成列の一致、制約の実行可能性、関数評価の成功は
保証しません。実行不能なInstanceでも生成でき、異なるsample groupの状態が
同じ値になる場合もあります。

### 🛠 不正な変数参照を ValueError で報告 ([#1400](https://github.com/Jij-Inc/ommx/pull/1400))

`Instance` と `ParametricInstance` の構築や制約追加で未定義の変数を参照すると、
`ValueError` を返すようになりました。`Instance` の目的関数設定も同じ例外を返します。
固定済み変数・依存変数をアクティブな目的関数や制約で参照した場合や、パラメータを
Indicator の制御変数・OneHot/SOS1 の構成変数として指定した場合も `ValueError` になります。
エラーメッセージには検証対象の参照集合に含まれる該当IDを列挙し、設定に失敗した場合は
モデルを変更しません。

### 🛠 空のSampleSetでもsummaryのスキーマを維持 ([#1401](https://github.com/Jij-Inc/ommx/pull/1401))

`SampleSet.summary` は、常に `objective`（`float64`）、`feasible`（`bool`）の
順で列を返し、indexは名前が `sample_id`、型が `uint64` になります。
空の結果も同じスキーマを持つため、空の場合の分岐を挟まずに列選択・boolean filter・
結合を行えます。非空の結果でも、以前は `int64` と推論されていた小さなサンプルIDを
`uint64` に統一します。実行可能性と目的値が同じ候補はサンプルIDの昇順に並びます。

### 🛠 HiGHS アダプターで有限の境界値を保持 ([#1395](https://github.com/Jij-Inc/ommx/pull/1395))

HiGHS アダプターは、`1e20` 以上の値も含め、変数と制約の有限の境界値を
モデル構築から求解まで保持するようになりました。境界なしを表すのは、
明示的な無限大だけです。これにより、HiGHS 1.16.0 で巨大な定数制約が
求解前にエラーとなる問題を修正し、他の制約や変数の大きな有限境界が
変換時に無限大になることも防ぎます。定数制約のスケールは変更せず、
HiGHS に設定された実行可能性の許容誤差を適用します。

求解の呼び出しが失敗した場合やモデルの状態がエラーの場合は、解をデコードせず
`OMMXHighsAdapterError` を送出します。大きな有限境界によって数値的な問題が
生じる可能性は残りますが、その失敗を `InfeasibleDetected` として扱うことはありません。

### ⚠ 具象アダプターに `@final` を追加 ([#1419](https://github.com/Jij-Inc/ommx/pull/1419))

HiGHS、OpenJij SA、PySCIPOpt、Python-MIP の具象アダプターを継承すると、
型チェックでエラーになります。独自のアダプターを実装する場合は、
`ommx.adapter.SolverAdapter` または `ommx.adapter.SamplerAdapter` を継承してください。

### ⚠ OpenJij が渡された Instance を参照で保持 ([#1418](https://github.com/Jij-Inc/ommx/pull/1418))

`OMMXOpenJijSAAdapter(instance)` を直接構築する場合は、結果のデコードを含め、
Adapter を使い終えるまで `instance` を変更せずに保ってください。
サンプリング中に元の問題を編集する場合は、コンストラクタに `copy.copy(instance)` を
渡してください。クラスメソッドの `sample` と `solve` は引き続き準備用のコピーを作成します。

### ⚠ 候補を 1 件渡すときは State またはマッピングを使用 ([#1413](https://github.com/Jij-Inc/ommx/pull/1413))

1 件の候補を受け取る API には `State` または `Mapping[int, float]` を渡してください。
変数 ID と値のペアをリストやジェネレーターで持っている場合は、`State(dict(pairs))` で変換できます。
タプルをキーにすると `TypeError` が発生します。複数の候補をまとめて渡す場合、
`Samples` は引き続き候補の iterable を受け付けます。

### 🆕 係数のマッピングから Polynomial を構築 ([#1421](https://github.com/Jij-Inc/ommx/pull/1421))

`Polynomial(terms={(0, 1): 2.0, (): 1.0})` は多項式 `2 x₀ x₁ + 1` を表します。
各項の変数 ID をキーにまとめ、定数項には空のタプル `()` を使います。
`collections.UserDict` など、辞書以外のマッピングも渡せます。

## 3.0.0 Release Candidate 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0rc1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0rc1)

Beta 9 に続く、3.0.0 正式版に向けたリリース候補です。
Python SDK とすべてのソルバー adapter パッケージのバージョンは `3.0.0rc1` です。
Beta 9 から更新する場合は、以下の API と評価方法の変更を確認してください。
v2 から更新する場合は、上記の移行ガイドを参照してください。

### 🛠 semi型の変数で区間外のゼロを許容 ([#1386](https://github.com/Jij-Inc/ommx/pull/1386))

`SemiInteger` と `SemiContinuous` の変数で、保存された区間がゼロを含まない場合も
ゼロを許容するように修正しました。`Solution.feasible` と `SampleSet.feasible`、
およびそれぞれの `feasible_relaxed` に反映されます。
例えば、`lower=2, upper=4` のsemi-integer変数は `0` を許容します。
評価時の許容誤差内でゼロと一致する値も受け付け、それ以外の値には引き続き
区間への所属と整数性の条件を適用します。

### 🛠 ⚠ 実行不能な定数制約をソルバーの判定結果として扱う ([#1353](https://github.com/Jij-Inc/ommx/pull/1353))

HiGHSとPySCIPOptのAdapterは、`1 <= 0` のように実行不能なものも含め、
定数の通常等式・不等式制約を構築時に受け付けます。構造上は適用可能な制約として
ソルバーに渡し、ソルバーに設定された許容誤差で実行可能性を判定します。
ソルバーが実行不能と判定すると、通常のsolve/decode経路で
`ommx.InfeasibleDetected` を送出します。

Python SDK 2.6.xから、例外の種類と発生するタイミングが変わります。このケースで
構築時の `OMMXHighsAdapterError` や `OMMXPySCIPOptAdapterError` を捕捉していたコードは、
`solve()`、`solve_without_preparation()`、または `decode()` の呼び出しで
`InfeasibleDetected` を捕捉するように変更してください。

HiGHSでは、activeな決定変数がないモデルも内部の固定変数を使って求解します。
この補助変数はデコード後のOMMX状態には含まれません。実行可能な定数制約も
ソルバーの行として保持され、そのHiGHS双対値は対応するOMMX制約IDに紐付けられます。

HiGHSの無限大判定の閾値以上の定数行は、登録する間だけ `infinite_bound` を
引き上げ、失敗した場合も含めて直後に復元します。他の行やソルバーの設定は
従来の挙動を保ちます。

SCIPの縮約設定は既定値を保ちます。SCIPの `inforunbd` とHiGHSの
`UnboundedOrInfeasible` は、共通の `ommx.InfeasibleOrUnboundedDetected` を送出します。
同じ例外型を `ommx.adapter` からもimportできます。実行不能・非有界の確定結果とは
分けて捕捉し、追加解析が必要かを呼び出し側で判断してください。decodeは再求解しません。

このsignalは今後のPresolve・解析処理でも共有します。「実行不能または非有界」という
報告を保持し、独立に検証済みの証明書や、単に解が見つからなかった状態とは区別します。
共通の検出結果の意味は [#1003](https://github.com/Jij-Inc/ommx/issues/1003)、
SDK側での定数制約の簡約と早期検出は [#1188](https://github.com/Jij-Inc/ommx/issues/1188)
で追跡します。

### 🛠 QUBO/HUBO変換で微小な係数を保持 ([#1320](https://github.com/Jij-Inc/ommx/pull/1320))

`Instance.as_qubo_format()` と `as_hubo_format()` は、大きさによらず非ゼロの
係数と定数オフセットを保持します。同じ二値キーにまとめた係数も、厳密にゼロに
なった場合だけ除去し、機械イプシロンより小さな残差を保持します。
`to_qubo()` と `to_hubo()` のPreparation後の変換にも適用されます。
浮動小数点演算の扱いは {meth}`~ommx.Instance.as_qubo_format` を参照してください。

### 制約種別の名前を統一 ([#1390](https://github.com/Jij-Inc/ommx/pull/1390))

`ConstraintKind` の値に対する `str(kind)` と共通の診断メッセージは、小文字の
kebab-case による種別名 `regular`、`indicator`、`one-hot`、`sos1` を使います。
これらの表示文字列を比較するコードは更新してください。
`ConstraintKind.OneHot` などの型付きセレクタは変わりません。

### OneHot・SOS1の違反量 ([#1384](https://github.com/Jij-Inc/ommx/pull/1384))

OneHotとSOS1の違反量を、**制約を満たすために必要な最大修正量**に変更します。
複数の直し方がある場合は、変数ごとの修正量の最大値が最小になるものを選びます。
例えばOneHotの `(0.9, 0.2, 0)` を `(1, 0, 0)` に直す場合、各変数の修正量は
`(0.1, 0.2, 0)` なので、違反量は `0.2` です。

以前のプレリリース版では修正量を合計していました。新しい定義では、SOS1の
`(1, 0.00006, 0.00006)` の違反量は `0.00006` となり、許容誤差 `0.0001` で
実行可能になります。数学的には、条件を満たす状態までのL∞距離にあたります。

OneHotの評価・伝播では、0と1の許容範囲が重ならないよう、`0 < atol < 0.5`を
必須とします。サンプル評価とOneHotを含む保存済み結果の読み込みにも適用します。
評価時の許容誤差が`0.5`以上のOneHot結果は読み込めません。一般の許容誤差型の
制限は変更しません。

### ⚠ Active / inactiveへの整理 ([#1374](https://github.com/Jij-Inc/ommx/pull/1374))

モデルの `constraints` はすべてのroleの行を含むようになります。activeな接続済みハンドルには `active_constraints`、保持したinactive行には `inactive_constraints` を使います。`Removed*Constraint` は `Inactive*Constraint`、`relax_*` / `restore_*` は `deactivate_*` / `activate_*` に変更します。`from_components` の入力も `active_*` / `inactive_*` に揃えます。

`Instance` と `ParametricInstance` では、`constraint_names` を `active_constraint_names`、`extract_constraints(name)` を `extract_active_constraints(name)` に変更します。activeな制約だけを対象とする動作と返り値の型は変わりません。`Solution` と `SampleSet` では既存の名前を維持します。

各制約は `ConstraintRole` 型の `role` propertyを持ちます。`EVALUATION_ONLY` は数値評価に使い、`FEASIBILITY_CHECK` はさらに通常の実行可能性判定に使い、`ACTIVE` はさらにActive Formulationにも含めます。inactive行のroleは既定で `FEASIBILITY_CHECK`、`skip_feasibility_check=True` を指定すると `EVALUATION_ONLY` になります。inactiveはこの2つのroleの総称です。roleは制約をどこまで利用するかを表し、評価段階とは独立です。

`Solution.feasible` と `SampleSet.feasible` はpropertyのまま維持し、roleが `FEASIBILITY_CHECK` または `ACTIVE` の制約を判定します。`feasible_relaxed` もpropertyのまま、active制約のみを判定します。どちらも変数の定義域を検査します。SampleSetの `best_feasible` と `best_feasible_id` もpropertyを維持し、`feasible_ids()` は引数なしのメソッドです。実行可能性の判定とサンプル選択には `min_role` を渡しません。

`total_violation()` と `constraints_df` では、`EVALUATION_ONLY < FEASIBILITY_CHECK < ACTIVE` の順序で `min_role` 以上の行を対象とします。違反量合計の既定値は `FEASIBILITY_CHECK` で、`feasible` が検査する制約集合と一致します。`ACTIVE` を指定すると `feasible_relaxed` と同じ制約集合になります。`constraints_df` は `removed=` をこの下限引数に置き換え、既定値の `EVALUATION_ONLY` では全行を返し、常に `role` 列を含みます。理由には `include=["inactive_reason"]` を指定します。

v1のschemaは拡張せず、skipがtrueのデータのv1出力は失敗します。この状態を保存するにはv2を使ってください。APIの対応表は[移行ガイド](../migration/python_sdk_v2_to_v3.md)にあります。

protobuf形式の `ommx.v2` はまだ正式リリース前で、Python SDKのバージョンとは別です。今回の更新では、過去のプレリリース版v2データとの互換性を保証しません。フィールド番号・型・構造は変更されることがあり、番号が同じでも互換性を保証するものではありません。未対応の意味的拡張を拒否する `required_features` の仕組みは維持します。

Indicatorの評価結果のpropertyとDataFrame列は `indicator_on` に揃えます。評価した候補点でのIndicatorのON/OFFを表し、制約のroleとは独立です。

Indicatorの設定はboolの `activate_on_zero` から、`trigger_value=0` または既定値の `trigger_value=1` に変更します。整数のpropertyとDataFrame列は本体を適用する条件を表し、評価結果のboolは引き続き `indicator_on` で表します。Instance classの節では `allowed_indicator_trigger_values` を使い、許可しない発火値は `IndicatorTriggerNotAllowed` の `trigger_value` と `allowed_trigger_values` で報告します。

OneHot/SOS1の評価結果のpropertyは、サンプルごとの対応を返すものも含めて `active_variable` から `selected_variable` に変更します。DataFrame列も `selected_variable` と `selected_variable.<sample_id>` になります。候補点での選択を表す情報であり、変数や制約がActive Formulationに属するかどうかとは独立です。評価の動作は変わりません。

Active Formulationの変数も明示的に `active_decision_variables` と `DecisionVariableRole.Active` で表します。`state_role` の値は `"active"` です。Adapterはactiveな変数と制約を使い、行ごとの `used_ids` は参照関係を表す名前として維持します。

### 特殊制約の結果が欠落するv1書き出しを拒否 ([#1380](https://github.com/Jij-Inc/ommx/pull/1380))

`to_v1_bytes()` は旧OMMX SDK向けの互換シリアライズ方式です。V3の機能のうちv1形式で表現できないものには `to_v2_bytes()` を使います。
`Solution.to_v1_bytes()` と `SampleSet.to_v1_bytes()` は、Indicator・OneHot・SOS1の結果が残っている場合に `RuntimeError` を送出します。
非発火・成立済みの条件やinactiveの制約も対象です。これらを保持するには `to_v2_bytes()` を使ってください。
通常制約だけの結果は、他のv1出力制限を満たす場合に引き続き書き出せます。既存v1データの読込みは変わりません。
`from_v1_bytes()` は、数学的な意味を保ちながら旧データを可能な限り補完・正規化する互換読込みとして説明を揃えました。
現実装の制限も明示し、ヒーリングの拡充は [#1381](https://github.com/Jij-Inc/ommx/issues/1381) で別途扱います。
形式を指定したシリアライズについては[移行ガイド](../migration/python_sdk_v2_to_v3.md)を参照してください。

### 変換時に報告用の式を保持 ([#1363](https://github.com/Jij-Inc/ommx/pull/1363))

`Instance.substitute()`、`ParametricInstance.substitute()`、整数エンコーディングは、
名前付き関数・inactive の制約・既存の出力目的関数を Interpretation Context として保持します。
評価時に置換された変数の値を復元してから、これらの式を評価します。
既に固定済みまたは従属変数になっている変数を置換対象にするとエラーになります。
表現を変えるには、元のモデルからやり直すか、残っている独立変数を置換してください。

`Instance.partial_evaluate()` も名前付き関数の式を保持します。
単独の式を簡約したい場合は、明示的に `NamedFunction.partial_evaluate()` を呼び出してください。
値の復元については {meth}`~ommx.Instance.substitute` と
{meth}`~ommx.Instance.partial_evaluate` を参照してください。

### Python 3.11 以降を必須とし、SDK が Python 3.15 に対応 ([#1343](https://github.com/Jij-Inc/ommx/pull/1343))

Python 3.10 のサポート終了に伴う共通の方針として、SDK と Adapter パッケージの
最低対応バージョンを Python 3.11 に引き上げました。コア SDK は
PyO3 0.30.1 に更新して Python 3.15 に対応し、ABI3 wheel のベースラインも
Python 3.11 に引き上げています。free-threaded 版は ABI3t が使える Python 3.15 以降を
サポートします。Linux と macOS では通常版と free-threaded 版で同じ ABI3t wheel を
利用できます（[#1351](https://github.com/Jij-Inc/ommx/pull/1351)）。
Python 3.15 への対応はコア SDK で先行し、
Adapter の利用可否は接続するソルバーの Python 対応状況にも依存します。

pandas 3 を利用できるようになりました。PyArrow は引き続き、
Artifact の DataFrame を Parquet 形式で保存・復元するための必須依存です。

### 0 で発火する Indicator 制約 ([#1373](https://github.com/Jij-Inc/ommx/pull/1373))

Indicator は、制御する二値変数が 0 または 1 のときに本体を適用できます。
0 のときに適用するには `trigger_value=0` を指定します。既定値は引き続き 1 です。
例えば、`z` が 0 のときだけ適用する等式制約は次のように追加します。

```python
from ommx import Instance

instance = Instance.minimize()
z = instance.new_binary("z")
x = instance.new_binary("x")
instance.add_indicator_constraint((x == 1).with_indicator(z, trigger_value=0))
```

PySCIPOpt と Big-M 変換は両方の発火値に対応します。
Instance class で許可する発火値を制限でき、v2 シリアライズでは 0 で発火する Indicator に
必要な feature を宣言するため、未対応の reader は読み込みを拒否します。
詳細は[移行ガイドの Indicator の発火値](../migration/python_sdk_v2_to_v3.md)を参照してください。

### Indicator の本体の二値変数の冪を削減 ([#1357](https://github.com/Jij-Inc/ommx/pull/1357))

`Instance.reduce_binary_power()` は、active な目的関数と通常制約に加え、
active な Indicator の本体の冪も削減します。
Interpretation Context の式、ラベル、制約のコンテキストは保持します。
係数の演算に失敗した場合は、Instance 全体が変更前のまま残ります。
詳細は {meth}`~ommx.Instance.reduce_binary_power` を参照してください。

## 3.0.0 Beta 9

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b9-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b9)

### ⚠ 制約の種類を `ConstraintKind` で指定する ([#1329](https://github.com/Jij-Inc/ommx/pull/1329))

Beta 8 から移行するときは、`SpecialConstraintKind` や `"sos1"` などの文字列を
`ConstraintKind` の定数に置き換えてください。例えば `constraints.of_kind(ConstraintKind.Sos1)` が
返すビューは SOS1 固有の ID 型と行型を保持します。`constraints_df(kind=ConstraintKind.Sos1)`
で同じ種類の制約を DataFrame として取得できます。

`Kind`、`ConstraintKind`、`ProvenanceKind` には既知の定数があり、今後の SDK で種類が
増えることがあります。変数の定義域や制約の意味を解釈するコードでは、未知の種類を受け取った
場合の処理を用意してください。比較・ハッシュ・整数変換と `Kind.from_pb()` / `Kind.to_pb()`
は引き続き使えます。数値スカラーを対象とする拡張契約は[移行ガイド](../migration/python_sdk_v2_to_v3.md)を参照してください。

`instance.active_constraint_kinds` は有効な制約が存在するすべての種類を返し、
`instance.active_special_constraint_kinds` は特殊制約の種類だけを返します。
`lower_special_constraints` に `ConstraintKind.Regular` を渡すと、どの種類も変換する前にエラーになります。

OneHot 制約 30 を含む解では、違反量は型付き ID で取得し、テーブルは制約の種類を指定して取得します。

```python
from ommx import ConstraintKind, OneHotConstraintID

solution.constraint_violation(OneHotConstraintID(30))
solution.constraints_df(kind=ConstraintKind.OneHot)
```

### 🆕 値を列挙して決定変数の定義域を指定する ([#1112](https://github.com/Jij-Inc/ommx/pull/1112))

{class}`~ommx.DecisionVariable` で、明示的に列挙した数値の集合を正確な
定義域として表現できるようになりました。Instance を段階的に構築する場合は
{meth}`~ommx.Instance.new_finite_domain`、明示的な ID を持つコンポーネントを
作る場合は {meth}`~ommx.DecisionVariable.finite_domain` を使用します。

```python
from ommx import DecisionVariable, Instance

instance = Instance.minimize()
x = instance.new_finite_domain([0.1, 0.3, 0.5, 1.0], name="x")

assert x.kind == DecisionVariable.FINITE_DOMAIN
assert x.values == [0.1, 0.3, 0.5, 1.0]
instance.objective = x
assert instance.evaluate({x.id: 0.3}).feasible
assert not instance.evaluate({x.id: 0.4}).feasible
```

値の集合は空ではなく、重複のない有限な数値を含む必要があります。OMMX は
評価、サンプリング、v1/v2 シリアライズを通してこの集合を正確に保持します。
上下限は集合の最小値と最大値です。上下限だけを書き出すと集合に含まれない値まで許してしまうため、
ソルバー入力に有限定義域変数を使う問題を MPS に出力するとエラーになります。定義域と DataFrame での表現については
{meth}`~ommx.DecisionVariable.finite_domain` を参照してください。

## 3.0.0 Beta 8

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b8-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b8)

### 🛠 HiGHSの双対値を制約IDへ正しく対応付ける ([#1300](https://github.com/Jij-Inc/ommx/pull/1300))

HiGHSの各行とOMMX制約IDの対応を保持します。IDが飛び番の場合や、実行可能な定数制約を
ソルバーのモデルから省略した場合も、双対値を正しい制約へ戻せます。

### 🛠 制約IDの枯渇をpanicではなくエラーとして報告 ([#1269](https://github.com/Jij-Inc/ommx/pull/1269))

OneHot・Indicatorの単体変換と一括変換は、生成する通常制約のIDが足りない場合、
panicではなく `RuntimeError` を返します。一括変換では必要なIDの総数を事前に
確認するため、容量不足でInstanceが途中まで変更されることはありません。
最後のIDまで使い切る変換や、通常制約を生成しない変換は引き続き成功します。

### 🛠 SCIP の二次目的関数に対する初期解を修正 ([#1273](https://github.com/Jij-Inc/ommx/pull/1273))

SCIP の目的関数用補助変数にも、指定した初期値から計算した値を設定するようになりました。
元の問題で実行可能な初期値が、補助変数の未設定により実行不能になる問題を修正します。
`State`、ID キー辞書、`NamedState` のすべてに適用されます。
初期値を一部だけ指定した場合、SCIP の省略座標はゼロとして目的値を計算します。

### 🛠 penalty構築前の整数エンコードと一括置換 ([#1253](https://github.com/Jij-Inc/ommx/pull/1253))

`Instance.prepare()` は、slack変換の後、固定penaltyの前に整数エンコードを
実行します。`to_qubo()` と `to_hubo()` もこの順序を使うため、制約を二乗して
目的関数の項が増える前に書き換えます。非循環の置換は、置換同士の依存関係を
先に解決し、各多項式の項を一度走査してまとめて処理します。

penaltyによって無効化される制約には、エンコード後の式が保存されます。
制約の評価値と元の出力目的値は、決定変数の復元を通じて保持されます。
詳しくは {meth}`~ommx.Instance.prepare` を参照してください。

### ⚠ 全種類の制約でIDの番号を一意にする ([#1309](https://github.com/Jij-Inc/ommx/pull/1309))

`Instance`・`ParametricInstance`内では、inactiveを含む通常制約・Indicator・OneHot・SOS1の
全種類を通じてIDの番号が一意になります。自動追加や変換もこの共通空間から採番し、
評価後の`Solution`・`SampleSet`でもIDを維持します。

構築時とprotobuf読み込み時には種類間の番号重複をエラーとし、自動再採番はしません。
3.0.0 beta期間中に作成したデータも、番号が重複している場合は読み込めなくなります。
詳細は{class}`制約IDの規則 <ommx.Instance>`を参照してください。

### ⚠ 型付き制約IDとnativeな結果取得 ([#1289](https://github.com/Jij-Inc/ommx/pull/1289))

`Instance`・`ParametricInstance`・`Solution`・`SampleSet` は、全種類の制約を
所有元に追従する `.constraints` コレクションとして公開します。

```python
from ommx import ConstraintID

rows = solution.constraints
row = rows[ConstraintID(7)]
frame = solution.constraints_df(kind="regular")
```

コレクションは所有元を保持し、型付きIDで参照された行だけを取得します。整数キーは拒否します。
モデルの値はAttachedハンドル、結果の値はinactive制約の情報も含む個別のスナップショットです。
種類別プロパティは `.constraints` と `.removed_constraints` に統合し、
`get_constraint_by_id`・`get_removed_constraint_by_id`と結果の`constraint_ids`は
添字アクセスと列挙へ置き換えます。モデルの独立したコピーが必要ならAttachedの行を`.detach()`します。
`constraints_df`と4種類の制約メタデータDataFrameは、全所有元でキーワード引数`kind`が必須です。
`get_constraints`メソッドはありません。

`SampleSet.summary_with_constraints`は廃止します。サンプルごとの目的値と全体の実行可能性には
`summary`を、制約別の結果には`constraints`または`constraints_df(kind=...)`を使います。

`constraints.of_kind("sos1")`は、キーと行の具体型を保持するライブな`ConstraintFamilyView`を
返します。`constraints_df`と同じkind文字列を受け取り、整数の検索キーを選択した種類へ
自動昇格します。別種類のIDは拒否します。モデルの`removed_constraints`と結果の
コレクションでも同じ絞り込みを使えます。

モデル・結果のAPI、変換、診断、provenance、DataFrameで制約IDの種類を保持します。
IDの型は `ConstraintID`、`IndicatorConstraintID`、`OneHotConstraintID`、
`Sos1ConstraintID` です。種類が決まる入力では整数を自動昇格し、別種類のIDは拒否します。
返り値と辞書キーは常に型付きです。別種類のIDは等しくならず、`int()` や整数
インデックスへの変換機能もありません。`constraint_violation(id)` は型から種類を
判断するため、整数は拒否します。決定変数IDとサンプルIDは整数のままで、保存形式も変わりません。

詳しくは{class}`制約の評価結果の取得 <ommx.EvaluatedConstraintCollection>`と
[移行ガイド](../migration/python_sdk_v2_to_v3.md)を参照してください。

種類を横断する取得には、拡張可能な `ConstraintIDBase` と `ConstraintView` を使います。
特殊制約の種類が追加されても公開返り値型を変えず、具体的なIDによる添字アクセスでは
具体型を返します。ソルバー側は未対応種類を黙って除外せず、明示的に拒否します。

Attachedの行は所有元の同一性と型付きIDで比較し、Inactiveと結果の行は
スナップショットのデータとメタデータで比較します。コレクションとそのビューも
この比較に従います。型付きIDは `copy`・`deepcopy` に対応し、`.get()` は
具体的な行の型と代わりの値の型を保持します。不正な検索キーへのエラーは、
内部enumの抽出失敗を列挙せず、必要な型付きIDの指定方法を示します。

`Instance`・`ParametricInstance` の `extract_active_constraints(name)` は全種類のactiveな
制約を検索し、添字タプルからAttachedオブジェクトへの辞書を返します。
`Solution`・`SampleSet` の `extract_constraints(name)` は全種類を検索し、違反量への辞書を
返します。**通常制約も符号付きの式の値から非負の違反量に変わります。** 決定変数の
抽出と同様にparametersは無視し、種類をまたぐ添字の重複は`ValueError`にします。

`Instance`・`ParametricInstance` は `active_constraint_names: set[str]`、`Solution`・`SampleSet`
は `constraint_names: set[str]` で、対応する抽出メソッドと同じ対象の名前を列挙できます。
`ParametricInstance.decision_variable_names`も追加しました。
未設定の名前とパラメータ名は除外し、同名は1件にまとめます。

### 🆕 変数の名前と添字から State を作成 ([#1273](https://github.com/Jij-Inc/ommx/pull/1273))

`Instance.state_from_named_values()` で `NamedState` を対象インスタンスの
変数 ID に変換できます。モデルの再生成で ID が変わっても、初期値を再利用できます。

```python
state = instance.state_from_named_values({"x": {(0,): 1.0, (1,): 4.0}})
```

見つからないキーは `KeyError`、複数の変数に一致する名前・添字は `ValueError` になります。
文字列・整数への正規化でキーが重複する入力も `ValueError` になります。
SCIP アダプターの `initial_state` に `NamedState` を直接渡すこともできます。
SCIP での利用例は {meth}`~ommx_pyscipopt_adapter.OMMXPySCIPOptAdapter.solve`
を参照してください。

### 🆕 同梱のエージェントプラグインとスキルを取得 ([#1264](https://github.com/Jij-Inc/ommx/pull/1264))

`uv run ommx plugin path` と `uv run ommx plugin marketplace path` で、同梱プラグイン
と Claude Code のローカルマーケットプレイスを取得できます。`uv run ommx skill path`
はスキルの親ディレクトリ、`uv run ommx skill path ommx` は個別のスキルディレクトリを
返します。Agent Plugins と Claude Code の manifest を含む bundle は CLI に
埋め込まれ、内容と CLI バージョンに対応するキャッシュに展開されます。
現在の `SKILL.md` は配布確認用の
プレースホルダーで、OMMX の利用方法を説明する本文は別途追加します。
導入・更新手順は [OMMX のエージェントプラグインとスキルを取得・導入する](../how_to/agent_skills.md)
を参照してください。

### 🆕 Python SDK から OMMX CLI を実行 ([#1263](https://github.com/Jij-Inc/ommx/pull/1263))

Python SDK をインストールすると `ommx` コマンドも使えるようになります。
`ommx` に依存する uv プロジェクトでは、次のように実行できます。

```bash
uv run ommx --help
uv run ommx list
```

console script は Rust 実行ファイルと引数解析・コマンド実行・表示を共有し、
`OMMX_LOCAL_REGISTRY_ROOT` にも従います。`inspect` が表示する JSON のキー順も
一定になりました。導入手順は [OMMX CLI のインストールと実行](../how_to/manage_local_registry.md)、
Registry の管理は {ref}`Local Registry の cleanup workflow <experiment-cleanup-workflow>`
を参照してください。

## 3.0.0 Beta 7

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b7-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b7)

### 🛠 HiGHS のモデル構築時に求解を実行しないよう修正 ([#1237](https://github.com/Jij-Inc/ommx/pull/1237))

`OMMXHighsAdapter(instance)` はモデル構築のみを行うようになりました。
従来は、定数でない目的関数を設定するときに、制約を追加する前のモデルで求解を
実行していました。定数目的関数についても、定数値と最小化・最大化の方向を
HiGHS モデルに保持するようにしました。

モデル構築から求解・解の復元まで行う場合は `OMMXHighsAdapter.solve(instance)` を、
構築済みモデルを求解する場合は `adapter.solver_input.run()` を使ってください。
完全な使用例は {class}`HiGHS AdapterのReference <ommx_highs_adapter.OMMXHighsAdapter>`を参照してください。

項数の多い線形目的関数や制約を構築する際には、加算のたびに蓄積済みの式全体を
コピーせず、項を追加するようにしました。

### 🆕 Adapter パッケージの Python バージョン上限制限を撤廃 ([#1245](https://github.com/Jij-Inc/ommx/pull/1245))

HiGHS・PySCIPOpt・OpenJij の Adapter パッケージから、Python の要件 `<3.14` を
取り除きました。Python-MIP を含む 4 つの Adapter パッケージすべてで、
`requires-python = ">=3.10"` を指定しています。

これにより、Adapter 自体のメタデータによって Python 3.14 へのインストールが
拒否されなくなります。インストールには引き続き、利用する Python バージョンと
プラットフォームに対応した OMMX・ソルバー・その他の依存パッケージが必要です。

## 3.0.0 Beta 6

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b6-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b6)

### 🛠 QPLIB 読み込み時の二次係数を修正 ([#1208](https://github.com/Jij-Inc/ommx/pull/1208))

QPLIB の二次目的関数と二次制約を、元の問題どおりに読み込めるようにしました。
従来は形式上必要な係数 `1/2` が適用されず、二次項の寄与が 2 倍になっていました。
そのため、目的関数値が変わったり、公開されている実行可能解が実行不可能と判定されたりする場合がありました。

{meth}`~ommx.Instance.load_qplib` で作成して保存したモデルは、元の `.qplib`
ファイルから読み込み直してください。`ommx.dataset.qplib` は OMMX 2.8.0 向けに
公開した修正済みの配布を読み込むようになりました。旧配布がキャッシュされていても、
修正済みの配布を使います。詳細は {func}`~ommx.dataset.qplib`を参照してください。

### 🛠 MPS・MIPLIB 読み込み時にバイナリ変数を保持 ([#1202](https://github.com/Jij-Inc/ommx/pull/1202), [#1205](https://github.com/Jij-Inc/ommx/pull/1205))

MPS ファイルには、変数を整数として指定し、上下限を省略する書き方があります。
{meth}`~ommx.Instance.load_mps` と `ommx.mps.load_file()` は、Gurobi・HiGHS の
規約に従い、このような変数をバイナリ変数（`0` または `1`）として読み込むようになりました。
従来は上限のない一般整数変数として読み込まれ、解く問題が変わる場合がありました。
ファイルに上下限が明示されている場合は、その指定が優先されます。

影響を受ける保存済みモデルは、元の MPS ファイルから読み込み直してください。
`ommx.dataset.miplib2017` は OMMX 2.7.0 向けに公開した修正済みの MIPLIB 配布を
読み込むようになりました。旧配布がキャッシュされていても、修正済みの配布を使います。
詳細は {func}`~ommx.dataset.miplib2017`を参照してください。

### 🛠 変数の上下限と制約で許容誤差の判定を統一 ([#1192](https://github.com/Jij-Inc/ommx/pull/1192))

変数の値が上下限の範囲内にあるかどうかを、不等式制約と同じ絶対許容誤差の規則で
判定するようにしました。範囲内で許される整数値・バイナリ値を求めるときにも同じ規則を使います。
境界付近の値では、以前のプレリリースと判定が変わる場合があります。
詳しい規則は{meth}`~ommx.Bound.contains`を参照してください。

### 🛠 変数の種類を列挙型に統一 ([#1196](https://github.com/Jij-Inc/ommx/pull/1196))

{class}`~ommx.DecisionVariable` が変数の種類を受け取るときも返すときも、
{class}`~ommx.Kind` を使うように統一し、v2 と同じ動作に戻しました。
v3 プレリリースのコードで種類を整数値として直接渡している場合は、
`Kind.Binary` や `Kind.Integer` などに置き換えてください。
`DecisionVariable.binary()` などのコンストラクタや `DecisionVariable.BINARY` などの
別名は引き続き利用できます。詳細は [移行ガイド](../migration/python_sdk_v2_to_v3.md)を参照してください。

### ⚠ すべての特殊制約に違反量を導入し、実行可能性判定を統一 ([#1213](https://github.com/Jij-Inc/ommx/pull/1213))

すべての特殊制約（Indicator・OneHot・SOS1）に非負の制約違反量（violation）を導入し、
各制約にどの程度違反しているかを数値で確認できるようになりました。
通常制約を含むすべての制約の実行可能性判定を **`violation <= atol`** に統一しました。
この規則は、個々の制約に対して適用します。

Indicator の違反量は、条件が有効なときは内側の制約の違反量、無効なときは 0 です。
OneHot（ちょうど 1 つの変数が `1`、残りが `0`）と SOS1（非ゼロの変数が高々 1 つ）では、
制約を満たすために必要な変数値の変更量を絶対値で合計した最小値を使います。
許容誤差をこの合計に適用するため、個々には小さなずれでも、合計すると実行不可能と
判定される場合があります。

コードの移行では、`total_violation_l1()` を {meth}`~ommx.Solution.total_violation`
に置き換えてください。`total_violation_l2()` は削除しました。
合計には通常制約・Indicator・OneHot・SOS1 に加え、変換などで除去された制約の違反量も含みます。

```python
# Beta 6 の書式。現行の型付き ID の使い方は移行ガイドを参照。
solution.total_violation()
solution.constraint_violation(30, kind="one_hot")  # 既存の OneHot 制約 ID
solution.constraints_df(kind="sos1")[["feasible", "violation"]]
```

個別の制約では、`EvaluatedConstraint.feasible` を `is_feasible(atol=...)` に
置き換え、`SampledConstraint.feasible(atol=...)` はメソッドとして呼び出してください。
元の評価と同じ許容誤差を使うには、`solution.feasibility_atol` または
`sample_set.feasibility_atol` を渡します。Solution・SampleSet 全体の実行可能性を
確認するプロパティは引き続き利用できます。

SampleSet の実行可能性の判定と最良実行可能解の選択でも、
変数の上下限・種類を確認するようになり、取り出した Solution の判定と一致します。
変数に対するこれらの確認は `total_violation()` の合計には含まれないため、
合計が 0 であることだけでは解が実行可能とは限りません。

独自の許容誤差や特殊制約を含む結果を保存するときは、v2 形式を使ってください。
旧 v1 形式への書き出しでは、保持できる通常制約と変数値について SDK の既定の
許容誤差で実行可能性を計算し直します。
詳細は {ref}`移行ガイド <constraint-violation-migration>` を参照してください。

### ⚠ Big-M 定式化から SOS1 制約への変換をバッチ化 ([#1197](https://github.com/Jij-Inc/ommx/pull/1197), [#1223](https://github.com/Jij-Inc/ommx/pull/1223), [#1221](https://github.com/Jij-Inc/ommx/pull/1221))

「非ゼロの変数は高々 1 つ」という条件を、選択用のバイナリ変数と Big-M 不等式で
表している場合、{meth}`~ommx.Instance.promote_sos1_big_m` で明示的な SOS1 制約に
変換できます。変換時には、元と同じ数学的な問題を表していることを検証します。

リクエストは、選択用の変数の和を制限する制約の ID をキーとして、複数の定式化を
まとめる形式になりました。たとえば、バイナリ変数に対する既存の定式化
`x[2] + x[3] <= 1` が通常制約 ID `202` にある場合は次のように指定します。

```python
from ommx import Sos1BigMPromotionRequest, Sos1BigMSelectorClaim

request = Sos1BigMPromotionRequest({
    202: {
        2: Sos1BigMSelectorClaim.reused(),
        3: Sos1BigMSelectorClaim.reused(),
    },
})
report = instance.promote_sos1_big_m(request)
print(report.promoted)    # 元の制約 ID -> 新しい SOS1 制約 ID
print(report.rejections)  # 元の制約 ID -> 変換できなかった理由
```

既定の `mode="best_effort"` では、独立に変換できる定式化を適用し、変換できなかった
ものは理由を返します。すべての変換が成功することを要求するには `mode="strict"` を
使ってください。1 つでも変換できなければ {class}`~ommx.Sos1BigMPromotionBatchRejectedError`
が発生し、インスタンス全体を変更せずに終了します。

以前の `atol` 引数は取り除いてください。変換は評価時の許容誤差とは独立に、
数学的な同値性を検証するようになりました。また、指定された Big-M 不等式から
変数の上下限を絞り込み、変換が成功したものと一緒に適用します。
たとえば、`0 <= y <= 10`、`y <= 3*z`、`z` がバイナリ変数なら、`y` の上限を `3` にできます。
元の変数に対する目的関数と実行可能な値の組み合わせは保持しますが、
違反量や許容誤差の境界付近での判定は変わる場合があります。
選択用の変数を別に持つ場合の指定方法と移行例は、
{meth}`~ommx.Instance.promote_sos1_big_m` を参照してください。

### 🆕 線形制約を使って変数の上下限を絞り込む ([#1220](https://github.com/Jij-Inc/ommx/pull/1220))

制約に含まれる情報から、変数の上下限を狭められるようになりました。
たとえば、整数変数について `x + y <= 7` と `y >= 2` から `x <= 5` を導けます。

```python
from ommx import DecisionVariable, Instance, Sense

x = DecisionVariable.integer(0, lower=0, upper=10)
y = DecisionVariable.integer(1, lower=2, upper=10)
instance = Instance.from_components(
    decision_variables=[x, y], objective=x,
    constraints={100: x + y <= 7}, sense=Sense.Minimize,
)
changed = instance.tighten_bounds_simultaneously_once()
assert changed[0].upper == 5
```

このメソッドはインスタンスを更新し、変更された変数の ID と新しい上下限の辞書を返します。
利用する制約を指定する場合は、
`instance.tighten_bounds_simultaneously_once_using_constraints({100})` を使います。
各呼び出しは開始時の上下限を使って 1 回だけ計算します。
新しい上下限を他の制約へ反映させるには、再度呼び出してください。

対象となるのは対応する線形制約です。非線形制約・合成式・特殊制約や、
変数項が `max_terms`（既定値: 32）を超える線形制約はスキップします。
丸め誤差により、許容誤差の境界付近で実行可能性の判定が変わる場合があります。
対応する変数の種類と許容誤差の扱いは
{meth}`~ommx.Instance.tighten_bounds_simultaneously_once` のAPI Referenceを参照してください。

### 🆕 QPLIB の公開解を読み込む ([#1208](https://github.com/Jij-Inc/ommx/pull/1208))

公開されている `.sol` ファイルを読み込み、対応する問題で評価することで、
目的関数値と実行可能性を確認できるようになりました。

```python
from ommx import Instance, State

instance = Instance.load_qplib("QPLIB_0018.qplib")
state = State.load_qplib_solution(
    "QPLIB_0018.sol", num_variables=len(instance.decision_variables)
)
solution = instance.evaluate(state, atol=1e-8)
```

解ファイルで省略された変数には 0 を設定します。記載された目的関数値 `objvar` は
変数として扱わず、モデルの評価によって目的関数値を計算します。
`ommx.qplib.load_solution` も利用できます。
対応するファイルは {func}`~ommx.qplib.load_solution`を参照してください。

### 🆕 Rust 拡張からのデータ受け渡しに共通の例外を導入 ([#1216](https://github.com/Jij-Inc/ommx/pull/1216))

外部の Rust 拡張から Python SDK に OMMX オブジェクトを渡せない場合に、
{class}`~ommx.BridgeError` を捕捉できるようになりました。
転送方式の不一致や受け取り処理の登録失敗、転送中の失敗を扱います。
独立にビルドされた拡張からも同じ例外クラスが送出されます。
転送中の失敗では、元の Python 例外を `__cause__` から確認できます。
SDK または必要な bridge API が見つからない場合は `ImportError` になります。

## 3.0.0 Beta 5

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b5-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b5)

### 🛠 境界を含む `atol` 判定 ([#1181](https://github.com/Jij-Inc/ommx/pull/1181))

絶対許容誤差の比較は、差がちょうど`atol`となる境界を一貫して含むようになりました。
等式のresidualは $|f(x)| \leq \mathtt{atol}$ のときfeasible、不等式のresidualは
$f(x) < 0$ または $|f(x)| \leq \mathtt{atol}$ のときfeasibleです。scalar / sample
evaluation、regular / Indicator constraint、`Solution` / `SampleSet`の検証、v1 / v2の
deserializeで同じ規則を使います。

Functionのゼロ依存演算、Indicatorのactivation、OneHot / SOS1の分類、solver stateの
離散値canonicalization、fixed valueの整合性検証でも、targetとの差がちょうど`atol`の
値を含みます。境界をわずかに超える値は引き続き範囲外です。有限値の検証を所有するAPIは、
domain errorや整合性errorを返す前にNaNと無限大を引き続き拒否します。

### 🛠 evaluation時のsolver stateをcanonicalize ([#1174](https://github.com/Jij-Inc/ommx/pull/1174), [#1181](https://github.com/Jij-Inc/ommx/pull/1181))

{meth}`~ommx.Instance.populate_state`、{meth}`~ommx.Instance.evaluate`、
{meth}`~ommx.Instance.evaluate_samples`は、fixedでもdependentでもない有限な入力値と、
dependent targetの導出値を、decision variableのkindと呼び出し側の`atol`に従って
canonicalizeするようになりました。これらの値について、`0`または`1`との差が`atol`
以下のBinary値と、整数との差が`atol`以下のInteger / SemiInteger値は、境界上の値も含めて
対応する厳密な離散値として格納されます。canonicalizationとは
別に、kindとboundのfeasibilityを既存の規則で判定します。
ContinuousとSemiContinuousは丸めません。それ以外の有限値は、返された
{class}`~ommx.Solution`がfeasibilityを判定できるように保持し、非有限なstate値は
引き続き拒否します。

呼び出し側がfixedまたはdependent variableの値を渡した場合、その値は引き続き
整合性assertionとして扱います。検証後のstateには、Instanceが所有するfixed valueを
変更せずに格納するか、dependencyから導出してtarget kindに従いcanonicalizeした値を
格納します。dependencyはcanonicalized inputから評価するため、丸め前のsolver vectorを
もとに明示したdependent assertionが、導出値の`atol`内に入らず拒否される場合があります。
scalar / sample evaluationは同じ規則を使い、SampleIDの対応関係を保持します。

{meth}`~ommx.Instance.partial_evaluate`も、入力を検証した後、special constraintのpropagation、
expressionへの代入、定数化したdependencyの評価より前に同じ規則を適用します。そのため、
書き換え後のInstanceを評価した結果は、元のInstanceを直接評価した場合と同じcanonical
coordinateを使います。Instanceが既に所有するfixed valueは変更せず、既存のkind / bound
検証でpartial evaluationの受理範囲外となる値は引き続き拒否します。

### ⚠ 複合 `Function` 演算 ([#1158](https://github.com/Jij-Inc/ommx/pull/1158), [#1178](https://github.com/Jij-Inc/ommx/pull/1178), [#1181](https://github.com/Jij-Inc/ommx/pull/1181), [#1184](https://github.com/Jij-Inc/ommx/pull/1184))

{class}`~ommx.Function` はcompactなpolynomialに加えて、複合式も表現できるように
なりました。絶対値、符号関数、最小値、最大値、除算、符号付き32 bit整数による
累乗をPythonから直接構築できます。

```python
from ommx import DecisionVariable, Function

x = Function(DecisionVariable.continuous(1))
y = Function(DecisionVariable.continuous(2))
z = Function(DecisionVariable.continuous(3))

f = abs(x - 2).maximum(y) / (z + 1)
g = f**2
h = f.powi(-2)
```

名前付きの演算には {meth}`~ommx.Function.signum`、
{meth}`~ommx.Function.minimum`、{meth}`~ommx.Function.maximum` を使用します。
`f**n` と {meth}`~ommx.Function.powi` は同じ演算です。浮動小数や関数値の指数、
および反転累乗はサポートしません。評価時には、境界を含む
`abs(value) <= atol`をゼロと判定します。`signum`は`0`を返し、そのように
判定された値を分母にする除算や負の整数による累乗は`ValueError`になります。
複合式はOMMX protobuf payloadへ
flat な逆ポーランド記法（RPN）の命令列としてserializeされます。現在提供している
HiGHS、Python-MIP、PySCIPOpt、OpenJijの全adapterはpolynomialのみを受け付ける
input classを宣言しているため、各adapterが受け付けるfunction positionの複合式を
拒否します。

ゼロに依存する`Signum`、`Div`、負の`Powi`ノードは、式の構築、代入、部分評価を
経ても保持されます。後続の評価処理に渡す`atol`が、結果または定義域エラーを
決定します。特に、`Function`を定数や係数で除算した場合も複合式のままです。
`Function.evaluate_bound(..., atol=...)`も同じゼロ判定を区間評価へ適用します。
IndicatorのBig-M変換、特殊制約のlowering、integer slack変換も、導出するbound用の
`atol=`を受け取ります。これによりFunction bodyのゼロ判定は整合しますが、代数的な
loweringは離散値が厳密であることを仮定し、0や1に近いsolver出力を丸める処理は
行いません。省略時は`DEFAULT_ATOL`が使われます。integer slack変換は係数の正規化前に、
評価と同じ境界を含む条件 $f(x) < 0$ または
$|f(x)| \leq \mathtt{atol}$ で不等式を分類するため、微小な正値が
scaleによって暗黙に再分類されることはありません。厳密な多項式正規化は有限かつ
非ゼロの係数をすべて保持し、許容誤差によるcleanupを暗黙には行いません。近似的な
cleanupを将来提供する場合は、別の明示的なAPIになります。減算も、右辺を符号反転して
加算する場合と同じcanonicalizationに従います。そのため `x - (-y)` は可能ならcompact
polynomialへ戻り、係数overflowは遅延せず直ちに`ValueError`として通知されます。

`Function`が常にpolynomialとは限らなくなったため、複合式に対する
{meth}`~ommx.Function.degree` と {meth}`~ommx.Function.num_terms` は`None`を返します。
polynomial termのaccessorと {meth}`~ommx.Function.content_factor` は、複合式を空の
polynomialとして扱わず`TypeError`を送出します。演算順序、evaluation error、
serializationの詳細は {class}`FunctionのAPI Reference <ommx.Function>` を参照してください。

Instance class APIでは、このpolynomial要件を名前から明示するようにしました。
Python SDK 3.0.0 Beta 4で公開したAPIから、次の破壊的なrenameが含まれます。

| 変更前 | 変更後 |
|---|---|
| `DegreeBound` | `PolynomialRequirement` |
| `DegreeBound.at_most(n)` | `PolynomialRequirement.at_most(n)` |
| `DegreeBound.unbounded()` | `PolynomialRequirement.any_degree()` |
| `bound.maximum` | `requirement.maximum_degree` |
| `bound.includes(degree)` | `requirement.accepts_degree(degree)` |
| `objective_degree_bound` | `objective_polynomial_requirement` |
| `regular_constraint_degree_bounds` | `regular_constraint_polynomial_requirements` |
| `indicator_constraint_degree_bounds` | `indicator_body_polynomial_requirements` |

`PolynomialRequirement.any_degree()`が受け付けるのは任意次数のpolynomialであり、
複合された非polynomialの`Function`は含みません。

### 🆕 検証付きSOS1 Big-M promotion ([#1186](https://github.com/Jij-Inc/ommx/pull/1186))

{class}`~ommx.Sos1Constraint`は、memberのうち高々1つだけが
非零となる制約です。{meth}`Big-M formulation <ommx.Instance.promote_sos1_big_m>`は、
この条件をbinary selector、memberとselectorのlink制約、およびselectorの
cardinality制約で表します。

{class}`~ommx.Sos1BigMPromotionRequest`は、現在の`Instance`がこの
formulationを持つことを申請します。これは独立した変形申請であり、loweringの
rollbackや逆変換ではありません。promotion checkerは、現在の変数、domain、rowが
申請したformulationのrowをfirst-classなSOS1制約へ置き換えることを正当化する
十分条件を満たすことを検証します。

```python
from ommx import Sos1BigMPromotionRequest, Sos1BigMSelectorClaim

request = Sos1BigMPromotionRequest({
    102: {
        0: Sos1BigMSelectorClaim.reused(),
        1: Sos1BigMSelectorClaim.fresh(10, upper_link=100, lower_link=101),
    },
})
report = instance.promote_sos1_big_m(request, mode="strict")
sos1_id = report.promoted[102]
```

この例は、現在のstrict batch APIで1件のrequestを呼び出す形です。申請した
formulationの検証に失敗すると
{class}`~ommx.Sos1BigMPromotionBatchRejectedError`となり、`Instance`は
変更されません。戻り値の{class}`~ommx.Sos1BigMPromotion`はbatch全体のReportで、
`promoted` Mapから新しいSOS1 IDを取得できます。member、selectorの復元、
inactive rowの情報はInstanceから参照できます。

### 🆕 区間で定義する決定変数の逐次作成 ([#1185](https://github.com/Jij-Inc/ommx/pull/1185))

{class}`~ommx.Instance` が数値IDを自動で割り当てながら、既存の区間で定義する
すべての決定変数kindを作成できるようになりました。
{meth}`~ommx.Instance.new_binary` に加えて、
{meth}`~ommx.Instance.new_integer`、
{meth}`~ommx.Instance.new_continuous`、
{meth}`~ommx.Instance.new_semi_integer`、
{meth}`~ommx.Instance.new_semi_continuous` を利用できます。

```python
from ommx import Instance

instance = Instance.minimize()
count = instance.new_integer("count", lower=0, upper=10)
amount = instance.new_continuous("amount", lower=0)
batch = instance.new_semi_integer("batch", lower=2, upper=10)
rate = instance.new_semi_continuous("rate", lower=0.5, upper=4)
```

どのメソッドも式にそのまま利用できる
{class}`~ommx.AttachedDecisionVariable` を返します。`name` は引き続き省略可能な
位置引数で、`subscripts`、`parameters`、`description` はキーワード専用です。
新しい4メソッドでは、`lower` と `upper` もキーワード専用で指定できます。
さらに `new_integer` と `new_semi_integer` はキーワード専用の `atol` を受け取り、
省略時には {func}`~ommx.get_default_atol` が返す現在の既定値を使います。この2メソッドでは、
有限な lower endpoint を `ceil(lower - atol)`、有限な upper endpoint を
`floor(upper + atol)` へ正規化します。正規化後の区間に整数がない場合、`new_integer` は
`ValueError` を返し、`new_semi_integer` はゼロの選択肢を `[0, 0]` として保持します。
逐次modeling workflowの詳細は
{class}`~ommx.Instance`のAPI Referenceを参照してください。

各constructorは決定変数の定義全体を検証してから、rowとmodeling labelをまとめて
{class}`~ommx.Instance` へ追加します。boundまたはtoleranceが不正な場合や、既存の
決定変数IDの最大値が `2**64 - 1` で、それより大きい自動IDを割り当てられない場合も、
変数やlabelの一部だけが残ることはありません。

## 3.0.0 Beta 4

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b4-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b4)

### ⚠ `solve()`と`sample()`が入力を自動的にPrepare ([#1166](https://github.com/Jij-Inc/ommx/pull/1166))

`SolverAdapter.solve()`と`SamplerAdapter.sample()`は実行前にAdapterの推奨Preparationを
適用し、渡された{class}`~ommx.Instance`自体は変更しないようになりました。
Preparationをcustomizeするapplicationでは、Instanceをin-placeでPrepareし、代わりに
`solve_without_preparation()`または`sample_without_preparation()`を呼びます。

既存コードで移行が必要な破壊的変更は次の2点です。

- `OMMXOpenJijSAAdapter.sample(..., initial_state=...)`と
  `OMMXOpenJijSAAdapter.solve(..., initial_state=...)`は利用できなくなりました。Instanceを
  明示的にPrepareしてから、
  `OMMXOpenJijSAAdapter.sample_without_preparation(instance, initial_state=...)`または
  `OMMXOpenJijSAAdapter.solve_without_preparation(instance, initial_state=...)`を呼びます。
- 独自Adapterは`solve_without_preparation()`または`sample_without_preparation()`を実装し、
  backendの実行処理をそこへ移します。Adapter固有optionを`solve()`または`sample()`でも
  提供する場合、これらのmethodではcopyをPrepareし、optionをpreparation-free methodへ
  転送します。

Adapter inputに`output_objective`がある場合、HiGHSとPython-MIPはdual valueを省略します。
2つの呼び出し方は
[Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md)を参照してください。

### ⚠ Solver Preparationで入力objectiveを保持 ([#1167](https://github.com/Jij-Inc/ommx/pull/1167))

`to_qubo()`と`to_hubo()`は、変換後のactive `Instance`にsolverが使う
minimization energyを保持しつつ、`Solution`と`SampleSet`には入力instanceが
公開していたobjective semanticsを保持するようになりました。

```python
from ommx import DecisionVariable, Instance, Sense

x = DecisionVariable.binary(0)
instance = Instance.from_components(
    sense=Sense.Maximize,
    objective=x,
    decision_variables=[x],
    constraints={0: x == 1},
)

instance.to_qubo(uniform_penalty_weight=2.0)
state = {0: 0.0}

assert instance.sense == Sense.Minimize
assert instance.objective.evaluate(state) == 2.0
assert instance.evaluate(state).sense == Sense.Maximize
assert instance.evaluate(state).objective == 0.0
assert instance.evaluate_samples({0: state}).sense == Sense.Maximize
assert instance.evaluate_samples({0: state}).objectives[0] == 0.0
```

従来のdriverはactive senseを戻し、penalized solver energyを評価結果に使っていたため、
これは最新stable Python SDKからのbreakingな修正です。返すQUBO/HUBO係数の
意味は変わりません。

明示的なoutput objectiveを持つ`Instance`または`ParametricInstance`は、v1 wire formatで
losslessに表現できません。この場合`to_v1_bytes()`は`RuntimeError`を送出するため、
`to_v2_bytes()`を使用してください。

Penalty変換後のoptimalityも保守的に変換され、active formulationのproofを
移せない評価結果は`Optimality.Unspecified`のままです。実行可能な事後条件は
{meth}`~ommx.Instance.to_qubo`、{meth}`~ommx.Instance.to_hubo`、
{meth}`~ommx.Instance.evaluate`、{meth}`~ommx.Instance.evaluate_samples`に記載されています。
明示的なPreparation workflowは
[Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md)を参照してください。

### ⚠ Adapter applicability を `INPUT_CLASS` だけで定義 ([#1163](https://github.com/Jij-Inc/ommx/pull/1163))

`SolverAdapter.check_applicability()` と `require_applicable()` は、完全な
applicability 条件として `INPUT_CLASS` membership だけを使うようになりました。
Adapter が所有していた第2の precondition 層は廃止し、
`AdapterPreconditionViolation`、`ConstraintRef`、`_check_preconditions()`、report の
`preconditions_checked` と `precondition_violations` field を削除しました。

両 method は `InstanceClassMembershipReport` を直接返すようになり、
`AdapterApplicabilityReport` wrapper は削除されました。`report.is_applicable` は
`report.is_member`、`report.input_membership` は `report` に置き換えてください。
`AdapterNotApplicableError` では、`error.report` が membership report そのものであり、
Adapter identity は `error.adapter` から取得できます。

Adapter 実装は、受け入れる model の条件をすべて `INPUT_CLASS` で表現する必要があります。
Converter 固有の表現検査や backend の上限検査は solver input の構築経路に残りますが、
その失敗は `AdapterNotApplicableError` ではなく conversion または backend の error です。
特に OpenJij の signed ID と finite coefficient の検査は sampler input の構築時に
行われるようになりました。責務境界の詳細は
{class}`~ommx.InstanceClass`と
{mod}`Adapter Reference <ommx.adapter>`を参照してください。

### Adapter の input class 宣言を必須化 ([#1160](https://github.com/Jij-Inc/ommx/pull/1160))

具体的な `SolverAdapter` / `SamplerAdapter` 実装では、`INPUT_CLASS` を
非 Optional の `ClassVar[InstanceClass]` として宣言する必要があり、`None` は
有効な宣言ではありません。リポジトリ内の Adapter も `InstanceClass` を直接公開するため、
呼び出し側は `is not None` の確認なしで `Adapter.INPUT_CLASS` を
{meth}`~ommx.Instance.prepare` に渡せます。宣言がない場合は、applicability の確認時に
引き続き明確な `TypeError` を送出します。契約の全体像は
{mod}`Adapter Reference <ommx.adapter>`を参照してください。

## 3.0.0 Beta 3

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b3-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b3)

### 🛠 Model / sample error を呼び出し側の回復方法に応じて通知 ([#1104](https://github.com/Jij-Inc/ommx/pull/1104)、[#1105](https://github.com/Jij-Inc/ommx/pull/1105)、[#1107](https://github.com/Jij-Inc/ommx/pull/1107))

Function、polynomial、constraint、named function、`Instance` のevaluation APIは、
RustからPythonへの共通error boundaryを直接使います。呼び出し側が渡したstateの不足・
未知のID・不正な値と、回復可能なdependent-variable assertionは`ValueError`になります。
Functionとpolynomialを直接partial evaluationする場合は`CoefficientError`を保持し、
`Instance`が所有するdependencyの正規化とinactive制約の再有効化で発生した
coefficient failureは`RuntimeError`にfallbackします。

Decision variableの追加とsubstitution、`Function.content_factor`、OneHot/SOS1の
構築も、このboundaryを直接使います。Decision variable / parameter IDの衝突、
不正なsubstitution、表現できないcontent factor、空の特殊制約は、Rust SDKの
signal ownerを保持したまま`ValueError`になります。型付けされていないdefensive
invariant failureは、引き続き`RuntimeError`にfallbackします。

`Samples.append`も同じboundaryへ重複sample IDを伝播し、変更前に入力IDをすべて
検証するため、失敗してもcollectionは変更されません。`Instance.random_samples`は、
state group数とsample数の不整合、およびinclusiveなsample ID rangeの容量不足を
`ValueError`として通知します。`u64`全域のID rangeと正しい正数partitionは、
integer overflowやstrategy panicなしで生成できます。

### 🆕 Solver Adapter 共通のモデル準備フロー ([#1147](https://github.com/Jij-Inc/ommx/pull/1147)、[#1152](https://github.com/Jij-Inc/ommx/pull/1152)、[#1153](https://github.com/Jij-Inc/ommx/pull/1153)、[#1154](https://github.com/Jij-Inc/ommx/pull/1154))

Solverごとに受け付けるモデルの形は異なります。Beta 3では、使いたいSolverに合わせて
{class}`~ommx.Instance` を変換する操作を、共通のフローで行えるようになりました。
Adapterの推奨Policyを取得し、application固有の選択を必要に応じて変更して、
{meth}`~ommx.Instance.prepare` を呼び出します。その同じinstanceをAdapterへ渡します。
Adapterの直接呼び出しは引き続き厳格であり、受け付けられる形にするためのpreparationや
instanceの変更を暗黙には行いません。

```python
from ommx_highs_adapter import OMMXHighsAdapter

input_class = OMMXHighsAdapter.INPUT_CLASS
assert input_class is not None
policy = OMMXHighsAdapter.recommended_preparation_policy()
# Applicationに異なる選択が必要なら、ここでPolicyを調整します。

instance.prepare(input_class, policy)
solution = OMMXHighsAdapter.solve(instance)
```

HiGHS、Python-MIP、PySCIPOpt、OpenJijはいずれもこのフローを利用できます。各Adapterの
推奨Policyには、そのSolverで一般的に必要となるモデル変換が設定されています。一方、
安全な共通defaultを決められない選択はユーザーが制御します。例えばBeta 3では、制約付き
モデルをOpenJij向けに準備する際、最小化・最大化に適した向きで固定penaltyを適用しますが、
その大きさはユーザーが選択します。

`prepare()` はinstanceをin-placeで更新します。Solverが返したsolutionやsampleを評価する
ときは、変換前の変数値を復元し、preparation中に取り除かれた制約を検査できます。後の
preparation stepが失敗した場合、それより前に完了した変更はinstanceに残ります。v2または
Beta 2から移行する場合は、OpenJijのモデル変換optionとpre-release版の
`OpenJijPreparation*` APIを、この共通フローに置き換えてください。exact inputの意味は
{class}`~ommx.InstanceClass`、Policyと実行の責任境界は
{meth}`~ommx.Instance.prepare`、完全な利用例は
[OpenJijによるサンプリング](../examples/tsp_sampling_with_openjij_adapter)、対応するAPIの
置き換えは[Python SDK v2からv3へのマイグレーションガイド](../migration/python_sdk_v2_to_v3.md)
を参照してください。

## 3.0.0 Beta 2

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b2-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b2)

### ⚠ `SolverAdapter.INPUT_CLASS` と明示的な OpenJij preparation ([#1084](https://github.com/Jij-Inc/ommx/pull/1084)、[#1085](https://github.com/Jij-Inc/ommx/pull/1085)、[#1086](https://github.com/Jij-Inc/ommx/pull/1086)、[#1087](https://github.com/Jij-Inc/ommx/pull/1087)、[#1088](https://github.com/Jij-Inc/ommx/pull/1088))

{class}`~ommx.adapter.SolverAdapter` に、変換なしでAdapterが直接扱える
{class}`~ommx.Instance` の集合を表す `INPUT_CLASS` を導入しました。
source instanceを `INPUT_CLASS` に属するinputへ変換する操作を `Prepare` と呼びます。
現時点でpreparationを提供するのはOpenJijだけですが、今後のupdateで
`SolverAdapter` の共通workflowとして標準化する予定です
（[#1111](https://github.com/Jij-Inc/ommx/issues/1111)）。

`INPUT_CLASS` は、{class}`~ommx.InstanceClassClause` の有限和である
{class}`~ommx.InstanceClass` です。各clauseには、activeな変数kind、目的関数と制約の
次数、通常制約とIndicator制約のrelation、OneHot / SOS1制約の有無、最適化senseを
指定できます。例えば、線形目的関数と線形制約だけを受け入れるclassを記述できます。
指定できる条件の詳細は {class}`~ommx.InstanceClassClause` を参照してください。
membershipは渡されたinputそのものについて評価し、
{class}`~ommx.InstanceClassMembershipReport` がclauseごとの構造化されたmismatchを
返します。

`OMMXHighsAdapter`、`OMMXPythonMIPAdapter`、`OMMXPySCIPOptAdapter`、
`OMMXOpenJijSAAdapter` は、それぞれ具体的なinput classを宣言します。class外の入力は
backend構築前に {class}`~ommx.adapter.AdapterNotApplicableError` で拒否されます。
構造化された不一致は `check_applicability()` で確認できます。HiGHSとPython-MIPは
線形モデル、PySCIPOptは対応する二次・Indicator・SOS1形式、OpenJijは制約なしBinary
最小化問題を受け入れます。Adapterは特殊制約を暗黙にlowerしません。
特殊制約は {attr}`~ommx.Instance.active_special_constraint_kinds` で確認し、
{meth}`~ommx.Instance.lower_special_constraints` で選択したkindだけを明示的にlowerします。
この操作はinput classへのmembershipとは独立しています。

OpenJijの `sample()` / `solve()` は、Integer encoding、sense反転、slack変換、
特殊制約lowering、penalty選択を暗黙に行いません。別の入力を明示的に準備し、
変換元の意味が必要な場合は結果をsource modelに対して評価します。

```python
from ommx_openjij_adapter import (
    OMMXOpenJijSAAdapter,
    OpenJijPreparationConfig,
)

config = OpenJijPreparationConfig(
    uniform_penalty_weight=20.0,
)
preparation = OMMXOpenJijSAAdapter.prepare(source, config=config)
prepared_samples = OMMXOpenJijSAAdapter.sample(preparation.input)
source_samples = preparation.evaluate_source(prepared_samples)
```

有限penaltyとapproximate integer slackは明示的なopt-inが必要です。prepare後の値は
別の {class}`~ommx.Instance` なので、sourceから推論せず `preparation.input` 自体の
applicabilityを確認してください。受け入れるmodel classとpreparationの詳細は
{class}`~ommx.InstanceClass` と
{meth}`~ommx.Instance.prepare` および
[OpenJij tutorial](../examples/tsp_sampling_with_openjij_adapter) を参照してください。

2.6.1から移行する場合、非対応入力にはAdapter固有exceptionではなく
`AdapterNotApplicableError`をcatchしてください。infeasibilityのcanonicalな型は
`ommx.InfeasibleDetected` です（既存の `ommx.adapter` aliasも利用できます）。
`response_to_samples()` は `decode_to_samples()` に、`sample_qubo_sa()` は上記の明示的な
workflowに置き換えてください。新しいAPIはraw `Samples`ではなく評価済みの`SampleSet`を
返します。

### 🆕 Experiment / Run の lifecycle reason を永続化 ([#1109](https://github.com/Jij-Inc/ommx/pull/1109))

failed / interrupted になった Experiment と Run に、簡潔な理由を Experiment
config 内へ保存できるようになりました。Python の context manager は exception
の型と message を自動的に記録し、永続化された値を
{attr}`~ommx.experiment.Experiment.lifecycle_reason` と
{attr}`~ommx.experiment.SealedRun.lifecycle_reason` から取得できます。

```python
from ommx.experiment import Experiment

try:
    with Experiment("example.com/team/experiment:latest") as experiment:
        with experiment.run():
            raise RuntimeError("solver process exited")
except RuntimeError:
    pass

assert experiment.lifecycle_reason == "RuntimeError: solver process exited"
assert experiment.runs[0].lifecycle_reason == "RuntimeError: solver process exited"
```

reason は archive や registry transport をまたいで保持されます。Python の context
manager が取得する exception reason は空白を正規化し、Unicode 文字で512文字に制限
します。超過した値の末尾は省略記号になります。この制限は永続化する metadata の
サイズを抑えますが、内容を秘匿化するものではありません。lifecycle reason は adapter
diagnostics ではないため、secret、traceback、local variable、environment value を
含めないでください。outcome detail を持たない既存の Experiment Artifact は、従来どおり
`None` として読み込めます。

### 🛠 Rust SDK error を一貫した Python exception として通知 ([#1087](https://github.com/Jij-Inc/ommx/pull/1087)、[#1090](https://github.com/Jij-Inc/ommx/pull/1090)、[#1096](https://github.com/Jij-Inc/ommx/pull/1096)、[#1097](https://github.com/Jij-Inc/ommx/pull/1097)、[#1099](https://github.com/Jij-Inc/ommx/pull/1099)、[#1100](https://github.com/Jij-Inc/ommx/pull/1100)、[#1101](https://github.com/Jij-Inc/ommx/pull/1101)、[#1102](https://github.com/Jij-Inc/ommx/pull/1102))

Python binding は、Rust SDK が返す OMMX-owned signal type を entry point
ごとに個別変換せず、共通の PyO3 error boundary で Python exception へ変換する
ようになりました。failure の所有者と意味に応じて、次のように分類します。

- 不正な入力、不正な OMMX protobuf / QPLIB data、および domain 上の前提を
  満たせない操作は `ValueError`
- 存在しない variable、constraint、sample、named function、Artifact layer、
  Experiment / Run attachment は `KeyError`
- 未分類の SDK / infrastructure failure は `RuntimeError` への fallback

Python の引数抽出 failure は引き続き `TypeError` で、Python code が送出した
exception も変更せず伝播します。error messageにはOMMX fieldとsource contextが保持
されます。この方針はmodel操作、parser、Artifact / Experiment API、attachment、
registry操作、solver / sampler loggingに一貫して適用されます。

remoteの {meth}`~ommx.artifact.Artifact.load` と
{meth}`~ommx.experiment.Experiment.load` のfailureも同じ方針に従います。すべて
{class}`~ommx.artifact.RemoteArtifactError` を継承し、exact refが存在しない場合だけを
authentication、authorization、transport、invalid Artifactと区別するには
{class}`~ommx.artifact.RemoteArtifactNotFoundError` をcatchしてください。

Integer preparationのoperationには、`RuntimeError` と互換性のある3つの具体的な
exceptionも追加しました。{meth}`~ommx.Instance.log_encode` は、要求された変数を
exactにencodeできない場合に {class}`~ommx.LogEncodingError`、exact slack変換を
明示的な近似で置き換えられる場合に {class}`~ommx.ExactIntegerSlackError`、boundから
infeasibleが証明された場合に {class}`~ommx.InfeasibleDetected` を送出します。
既存の `except RuntimeError` はそのまま機能しますが、回復理由を区別する場合は
これらの具体的な型をcatchしてください。

### 🆕 構造制約の `VariableIDLike` 入力 ([#1078](https://github.com/Jij-Inc/ommx/pull/1078))

変数の identity だけが必要な構造制約の構築 API は、
`int | DecisionVariable | AttachedDecisionVariable` と定義される
`VariableIDLike` を受け取るようになりました。対象は
{class}`~ommx.OneHotConstraint`、{class}`~ommx.Sos1Constraint`、
{class}`~ommx.IndicatorConstraint`、および
{meth}`Constraint.with_indicator() <ommx.Constraint.with_indicator>` です。
制約は引き続き OMMX の変数 ID を内部に保存し、ID の getter も整数を返します。

```python
from ommx import DecisionVariable, OneHotConstraint, Sos1Constraint

xs = [DecisionVariable.binary(i) for i in range(3)]
one_hot = OneHotConstraint(variables=xs)
sos1 = Sos1Constraint(variables=[x.id for x in xs])
indicator = (xs[0] <= 1).with_indicator(xs[1])
```

{meth}`~ommx.Instance.log_encode` のように、本質的に ID の集合や mapping を扱う
API は従来どおり ID ベースです。

modeling workflow については {class}`~ommx.IndicatorConstraint`・{class}`~ommx.OneHotConstraint`・{class}`~ommx.Sos1Constraint` を
参照してください。

### 🆕 Instance の incremental modeling ([#1077](https://github.com/Jij-Inc/ommx/pull/1077))

{class}`~ommx.Instance` が数値 ID の割り当てを担い、モデルを段階的に構築できるようになりました。{meth}`~ommx.Instance.maximize` または {meth}`~ommx.Instance.minimize` で開始し、{meth}`~ommx.Instance.new_binary` で attached binary 変数を作成した後、目的関数の設定と制約条件の追加を直接行えます。明示的な ID を持つコンポーネントを組み立てる既存の {meth}`~ommx.Instance.from_components` も引き続き利用できます。曖昧な名前を持つ互換 alias `Instance.empty()` は static type checker 上で deprecated になりました。代わりに `Instance.minimize()` を使用してください。

```python
from ommx import Instance

instance = Instance.maximize()
x = instance.new_binary("x")
y = instance.new_binary("y")
instance.objective = x + y
instance.add_constraint(x - y == 1, "c1")
```

`new_binary` と `add_constraint` には、`name`、`subscripts`、`parameters`、`description` からなる ModelingLabel 全体を指定できます。詳しい workflow は{class}`~ommx.Instance`のAPI Referenceを参照してください。
決定変数 ID の最大値がすでに `2**64 - 1` の場合、`new_binary` は Rust の panic を伝播せず `ValueError` を送出します。

## 3.0.0 Beta 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b1)

### ⚠ legacy v1 `ConstraintHints` を advisory metadata として扱う ([#1058](https://github.com/Jij-Inc/ommx/pull/1058))

{meth}`Instance.from_v1_bytes <ommx.Instance.from_v1_bytes>` または {meth}`ParametricInstance.from_v1_bytes <ommx.ParametricInstance.from_v1_bytes>` で legacy v1 payload を読み込む際、`ConstraintHints` を無視し、参照されている通常制約とその context を保持するようになりました。構造的に正しそうな hint であっても first-class one-hot / SOS1 制約へ自動昇格しないため、未検証の metadata が実行可能集合や adapter の required capability を変更することはありません。特殊制約を暗黙に追加しないため、読み込んだ instance は v1 へ再シリアライズできます。

first-class 特殊制約が必要な場合は、legacy hint だけを根拠にせず、信頼できる modeling input から構築してください。詳細は [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) を参照してください。

### ⚠ Experiment 専用 artifact type ([#1033](https://github.com/Jij-Inc/ommx/pull/1033))

commit 済み Experiment Artifact は、OCI Manifest の `artifactType` として
汎用の `application/org.ommx.v1.artifact` ではなく
`application/org.ommx.v1.experiment` を書くようになりました。
Experiment を読み込むときは、Experiment config を decode する前に root
artifact type を検証します。これにより、config descriptor が Experiment config
media type を持っているだけの汎用 Artifact を Experiment として解釈しません。

この変更では、以前の 3.0 alpha build が汎用の
`application/org.ommx.v1.artifact` を `artifactType` として書いた
Experiment Artifact との互換性は意図的に提供しません。そのような alpha 期の
Artifact は、Experiment 専用 artifact type を書く build で作り直してください。

### 🆕 Experiment Sampling record ([#1055](https://github.com/Jij-Inc/ommx/pull/1055))

{meth}`~ommx.experiment.Run.log_sample` で
{class}`~ommx.adapter.SamplerAdapter` を呼び出し、返された完全な
{class}`~ommx.SampleSet` を独立した {class}`~ommx.experiment.Sampling`
recordとして記録できるようになりました。sampling が成功していれば、SampleSet に
feasible sample がなくてもSamplingは `finished` になります。solver呼び出しは引き続き
{class}`~ommx.experiment.Solve` として記録され、outputは `Solution | None` です。

```python
from ommx import SampleSet
from ommx.experiment import Experiment
from ommx_openjij_adapter import OMMXOpenJijSAAdapter

with Experiment() as experiment:
    with experiment.run() as run:
        sample_set = run.log_sample(OMMXOpenJijSAAdapter, instance, num_reads=100)

output = experiment.runs[0].samplings[0].output
assert isinstance(output, SampleSet)
```

`Run.log_sample(..., store_diagnostics=True)` では `Run.log_solve` と同じ adapter
diagnostics channel を利用できます。SolveとSamplingの記録モデルは
{class}`~ommx.experiment.Experiment` を参照してください。

### 🆕 Attachment の透過圧縮と streaming write ([#1054](https://github.com/Jij-Inc/ommx/pull/1054))

{class}`~ommx.experiment.Experiment` と {class}`~ommx.experiment.Run` の
attachment logging method に `compression="zstd"` を指定できるようになりました。
OMMX は `+zstd` media-type suffix と予約済みの圧縮 annotation を付けた layer を
保存しますが、`attachment_media_type`、`get_attachment`、型付き getter、codec、
ファイル書き出しでは元の media type と展開済み payload を返します。展開するのは
annotation で識別された layer だけなので、元から `+zstd` で終わる論理 media type
も曖昧になりません。

```python
experiment.log_json("trace", trace_values, compression="zstd")
experiment.log_file("solver-log", log_path, compression="zstd")
```

`log_file` はファイル全体を先に buffer せず、Local Registry の content-addressed
write へ streaming するようになりました。

### 🆕 Local Registry ref の削除と Experiment retention ([#1053](https://github.com/Jij-Inc/ommx/pull/1053))

`ommx.artifact.remove_image()` で、content-addressed blob を削除せずに named
または anonymous image ref を Local Registry から削除できるようになりました。戻り値は
atomic に削除した Manifest digest、ref が存在しなければ `None` です。CLI では
`ommx rm <ref>` を使います。出力には、到達不能なデータが独立した `ommx gc --delete`
によって grace period 後に削除されるまで残ることも表示されます。

削除時の output には、そのまま実行できる
`ommx restore-ref <ref> <manifest-digest>` command が表示されます。Python では
`ommx.artifact.restore_image()` が同じ操作に対応します。restore は CAS に残っている
完全な Manifest closure を検証し、削除 GC と直列化されます。ref がすでに別 digest へ
移動している場合は上書きを拒否します。

`ommx.artifact.prune_anonymous()` に `experiments=True` を指定すると anonymous
Experiment refs も対象になり、`older_than="7d"` で経過時間に基づく retention を
設定できます。CLI では `ommx prune-anonymous --experiments --older-than 7d` が
同じ操作に対応します。到達可能性と GC を含む全体の workflow は
{ref}`Local Registryの整理 <experiment-cleanup-workflow>` を参照してください。

```python
from ommx.artifact import prune_anonymous, remove_image, restore_image

removed_digest = remove_image("example.com/team/experiment:obsolete")
assert removed_digest is not None
restore_image("example.com/team/experiment:obsolete", removed_digest)
prune_anonymous(delete=True, experiments=True, older_than="7d")
```

### 🆕 Experiment autosave 頻度の設定 ([#1052](https://github.com/Jij-Inc/ommx/pull/1052))

{class}`~ommx.experiment.Experiment` で、Run close 後に書く rolling draft
checkpoint をまとめたり、時間で制限したり、無効にしたりできるようになりました。
default は従来どおり close 済み Run ごとに 1 checkpoint です。autosave policy は現在の
unsealed session だけに属し、Experiment context が例外終了したときの failed / interrupted
checkpoint は無効にしません。

```python
from ommx.experiment import AutosavePolicy, Experiment

experiment = Experiment("example.com/team/sweep:latest")
experiment.set_autosave_policy(AutosavePolicy.every_n_runs(25))
```

時間で頻度を制限する場合は `AutosavePolicy.min_interval(seconds)`、Run-close 時の
復帰用 checkpoint が不要な場合は `AutosavePolicy.disabled()` を使います。復帰可能性と
保存量の tradeoff は {class}`~ommx.experiment.Experiment` を
参照してください。

### 🆕 Local Registry からの Artifact/Experiment 一覧 ([#1029](https://github.com/Jij-Inc/ommx/pull/1029))

`ommx.artifact.list_artifacts()` で、SQLite Local Registry に保存されたすべての
OMMX Artifact refを一覧できるようになりました。返される`ArtifactRef`にはimage
name、Manifest/Config digest、更新時刻、`artifactType`、Manifest annotation、
Pythonの`dict`としての完全なOCI Manifestが含まれます。

`ommx.experiment.list_experiments()` はExperiment固有のviewを提供します。返される
`ExperimentRef`にはさらにstatus、run/solve数、完全なExperiment Configが含まれます。
どちらの関数でも、任意の`prefix`をfull image reference文字列に対して指定できます。

内部 Experiment checkpoint ref は、default の `list_artifacts()` では非表示です。
`ommx.experiment.list_experiment_checkpoints()` は復帰用の view を提供し、元の
requested image-name prefix と `draft`、`failed`、`interrupted` status の任意の組合せで
filter できます。基礎となる registry ref の診断時に限り
`list_artifacts(..., include_internal=True)` を使います。

Manifest JSONとExperiment Config JSONはcontent digestをkeyとしてSQLiteにcache
されます。cache rowがない場合は一覧取得時にCASからbackfillし、それ以降の一覧では
各Experimentを構築する必要がありません。既存のversion 1 Local Registryは、refと
registry IDを維持したままversion 2へin-place migrationされます。ref ごとの cache
entry が不正な場合、可能であれば CAS から修復し、修復できなければ `RuntimeWarning`
とともにその ref を除外します。個別 ref identity が不正な場合も warning とともに
除外します。`strict=True` はこれらの個別 failure を error にします。SQLite schema、
query、cache write の failure は常に hard error です。

Experiment には `Experiment.set_annotation(...)` で caller-owned な manifest
annotation を保存できます。OMMX が予約している annotation key は引き続き拒否されます。

```python
from ommx.artifact import list_artifacts
from ommx.experiment import Experiment, list_experiment_checkpoints, list_experiments

with Experiment("example.com/team/experiments/demo:latest") as experiment:
    experiment.set_annotation("com.example.problem", "demo")

refs = list_experiments("example.com/team/experiments")
assert refs[0].annotations["com.example.problem"] == "demo"
assert refs[0].config["status"] == "finished"

artifacts = list_artifacts("example.com/team")
assert artifacts[0].manifest["artifactType"].startswith("application/org.ommx")

recoverable = list_experiment_checkpoints(
    "example.com/team/experiments",
    statuses=["draft", "failed", "interrupted"],
)
```

Local Registryのrefは、参照先のmanifest digestだけを保存するようになりました。
これに伴い`AnonymousArtifactRef.size`と`AnonymousArtifactRef.media_type`を削除しました。
descriptorのfieldはref一覧APIには含まれなくなります。

### 🆕 非有限 float の Run parameter ([#1043](https://github.com/Jij-Inc/ommx/pull/1043))

{meth}`~ommx.experiment.Run.log_parameter` は `float("inf")`、
`-float("inf")`、`float("nan")` を受け付けるようになりました。これらの値は
commit 済み Experiment Artifact を通して round-trip し、
{meth}`~ommx.experiment.Experiment.run_parameters_df` では pandas の nullable dtype
として復元されます。これにより、unbounded な比率や infeasibility summary など、
実験上正当な観測値を欠損セルと区別して保持できます。記録された `NaN` は float
の `NaN` のまま残り、欠損 float セルは pandas の `NA` として表現されます。

run-parameter table layer は、IEEE 754 の非有限値を保持できるよう JSON ではなく
MessagePack として保存します。個別の NaN payload bit は API の保証に含めません。

### 🆕 Unary integer encoding ([#1010](https://github.com/Jij-Inc/ommx/pull/1010))

有限な範囲を持つ integer 変数向けに、{meth}`~ommx.Instance.log_encode`
の sampler-friendly な代替として {meth}`~ommx.Instance.unary_encode` を追加しました。
integer 変数 `x` の範囲が `[lower, upper]` のとき、unary encoding は
`upper - lower` 個の binary 変数を追加し、`x = lower + sum(b)` として置換します。

任意の binary assignment が元の integer range 内の値に decode されるため、
encoding の妥当性を保つ制約や penalty は追加されません。補助変数の数は range
幅に対して線形に増えるため、狭い range では unary encoding を、広い range では
引き続き log encoding を使ってください。意図しない大量の補助変数作成を避けるため、
`Instance.unary_encode()` は `max_range`（既定値: `16`）を超える range 幅の変数を
拒否します。補助変数数を把握したうえで広い range を unary encoding する場合は、
`max_range` を明示してください。

`Instance.unary_encode(..., atol=...)` と `Instance.log_encode(..., atol=...)` は、
SDK の他の API と同じ ATol-aware な integer bound 正規化を使います。
`Instance.log_encode()` は、53 個を超える補助 binary 変数が必要になる integer
range を、非現実的に大きな encoded search space として拒否します。
また両方の encoder は、offset 加算後も各 integer 値を区別できるよう、
unit-spaced な `float` integer 範囲外の非 point range を拒否します。
固定済みの決定変数 ID を明示的に渡した場合は、固定値と dependent 変数割り当ての
source of truth が混在しないよう、置換前に拒否します。

```python
from ommx import DecisionVariable, Instance

x = DecisionVariable.integer(0, lower=2, upper=5)
instance = Instance.from_components(
    sense=Instance.MAXIMIZE,
    objective=x,
    decision_variables=[x],
    constraints={},
)

instance.unary_encode({0})
```

### 🆕 文脈付き Function formatting ([#1004](https://github.com/Jij-Inc/ommx/pull/1004), [#1011](https://github.com/Jij-Inc/ommx/pull/1011))

{class}`~ommx.Instance` と {class}`~ommx.ParametricInstance` に、
決定変数や parameter の modeling label を使って function を表示する
{meth}`~ommx.Instance.format_function` /
{meth}`~ommx.ParametricInstance.format_function` を追加しました。文脈を持たない
{class}`~ommx.Function` の text 表現は raw ID ベースのままです。

{class}`~ommx.Instance` と {class}`~ommx.ParametricInstance` に対する
{class}`str` / {func}`repr` は、objective・constraint・named function の式を
文脈付きで表示する compact summary を返すようになりました。これにより
`print(instance)` で、upstream の modeling tool から来た modeling label と
encoding 後の ID の対応を確認しやすくなります。

Notebook 上の preview には {meth}`~ommx.Instance.display_function` または
{meth}`~ommx.ParametricInstance.display_function` を使えます。これらは
truncation metadata を持ち、Jupyter では escape 済み HTML を表示する
{class}`ommx.display.FunctionDisplay` を返します。

```python
from ommx import DecisionVariable, Instance

x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(2)]
instance = Instance.from_components(
    sense=Instance.MINIMIZE,
    objective=x[0] + 2 * x[1],
    decision_variables=x,
    constraints={},
)

assert instance.format_function(instance.objective) == "x[0] + 2*x[1]"
preview = instance.display_function(instance.objective)
```

## 3.0.0 Alpha 8

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a8-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a8)

### ⚠ top-level `ommx` が Python SDK の公開 namespace になりました ([#979](https://github.com/Jij-Inc/ommx/pull/979))

SDK の domain class は `ommx.v1` ではなく top-level `ommx` から import します。内部 PyO3 extension module は引き続き `ommx._ommx_rust` ですが、ユーザーコードや adapter は top-level `ommx` を公開 API として扱ってください。

```python
from ommx import Instance, DecisionVariable, Function, Solution
```

`ommx.v1` は Python SDK の object namespace ではなくなりました。protobuf の wire-format schema/package 名や media type などを指す名前として予約され、`ommx.v1` から SDK domain class を import すると migration error になります。import 移行全体については [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) を参照してください。

### ⚠ Constraint metadata setter の名前整理 ([#975](https://github.com/Jij-Inc/ommx/pull/975))

Constraint metadata の置き換え操作は `set_*` prefix に統一しました。`Constraint.add_name`, `Constraint.add_description` と、`AttachedX` handle 上の同じ scalar 置き換え alias は削除しました。代わりに `set_name` と `set_description` を使ってください。

`add_parameters` は `add_parameter` や `add_subscripts` と同じく、既存の parameter map に指定された entry を merge する操作になりました。parameter map 全体を置き換える場合は `set_parameters` を使ってください。

### ⚠ Protobuf-backed annotation と read-only annotation view ([#939](https://github.com/Jij-Inc/ommx/pull/939))

{class}`~ommx.Instance`、{class}`~ommx.ParametricInstance`、{class}`~ommx.Solution`、{class}`~ommx.SampleSet` の annotation は、Python 側 wrapper の状態や Artifact descriptor だけでなく protobuf payload に保存されるようになりました。これにより、`to_v1_bytes()` / `from_v1_bytes()` と `to_v2_bytes()` / `from_v2_bytes()` で title、license、solver metadata、user extension annotation が保持されます。古い Artifact で descriptor にしか存在しない annotation は読み込み時に引き続き取り込みます。同じ OMMX key が protobuf と descriptor の両方にある場合は protobuf 側を優先します。

`annotations` property は read-only な `types.MappingProxyType[str, str]` projection になりました。`obj.annotations[...]` の変更や `obj.annotations = {...}` の代入はエラーになります。OMMX metadata は専用 property で更新し、user annotation は `add_user_annotation`、`add_user_annotations`、`replace_annotations` を使って更新してください。

```python
from ommx import Instance

instance = Instance.minimize()
instance.title = "portfolio"
instance.add_user_annotation("owner", "analytics")

restored = Instance.from_v1_bytes(instance.to_v1_bytes())
assert restored.title == "portfolio"
assert restored.get_user_annotation("owner") == "analytics"
```

{class}`~ommx.Solution` と {class}`~ommx.SampleSet` では、process metadata を `instance`、`solver`、`parameters`、`start`、`end` から扱えます。これらの field も protobuf bytes と Artifact の両方で round-trip します。

### 🆕 完全な solver state を作る `Instance.populate_state` ([#944](https://github.com/Jij-Inc/ommx/pull/944))

{meth}`~ommx.Instance.populate_state` を Python SDK から使えるようにしました。部分的な solver state を Instance に対して検証し、Instance が所有する固定変数、irrelevant な変数、dependent variable を補完して、すべての決定変数を含む {class}`~ommx.State` を返します。

```python
from ommx import DecisionVariable, Instance

x = {i: DecisionVariable.continuous(i) for i in [1, 2, 5, 10, 99]}
instance = Instance.from_components(
    decision_variables=list(x.values()),
    objective=x[1] + x[2],
    constraints={},
    sense=Instance.MINIMIZE,
)
instance.substitute({10: x[1] + x[2], 5: x[10] + 1})
instance = instance.partial_evaluate({99: 4.0})

state = instance.populate_state({1: 2.0, 2: 3.0})
assert state.entries == {1: 2.0, 2: 3.0, 5: 6.0, 10: 5.0, 99: 4.0}
```

### ⚠ `Instance` 上の決定変数 role query ([#946](https://github.com/Jij-Inc/ommx/pull/946))

Python SDK では `DecisionVariableUsage` と `DecisionVariableUsageEntry` オブジェクトを公開しない形に整理しました。Adapter が solver input の変数を必要とする場合は {attr}`~ommx.Instance.active_decision_variables` を使い、state role は所有者である Instance から {meth}`~ommx.Instance.decision_variable_role`、{meth}`~ommx.Instance.decision_variable_roles`、{meth}`~ommx.Instance.fixed_decision_variables`、{meth}`~ommx.Instance.dependent_decision_variable_ids`、{meth}`~ommx.Instance.irrelevant_decision_variable_ids` で直接取得してください。

{meth}`~ommx.Instance.decision_variables_df` は引き続き `state_role` column を含むため、DataFrame ベースの workflow では別の usage object を作らずに `active`、`fixed`、`dependent`、`irrelevant` の分類を確認できます。

### ⚠ 固定された決定変数の値は Instance が所有するようになりました ([#959](https://github.com/Jij-Inc/ommx/pull/959))

固定された決定変数の値は、detached な {class}`~ommx.DecisionVariable` ではなく {class}`~ommx.Instance` / {class}`~ommx.ParametricInstance` が所有するようになりました。detached な {class}`~ommx.DecisionVariable` は変数定義と label の modeling snapshot ですが、owner 側の fixed-value state は持たないため、`DecisionVariable.substituted_value` は利用できません。

固定値の一覧は {meth}`~ommx.Instance.fixed_decision_variables` で確認してください。変数 handle 経由で見る必要がある場合は `instance.attached_decision_variable(id).substituted_value` を使います。{meth}`~ommx.Instance.decision_variables_df` の `substituted_value` column は引き続き利用でき、所有者である Instance から値を埋めます。

### 🛠 係数演算のエラーを Python の `ValueError` として返すようになりました ([#953](https://github.com/Jij-Inc/ommx/pull/953))

Python で式を組み立てるときの演算や比較は、失敗しない Rust operator に依存せず、係数演算のエラーを `ValueError` として返すようになりました。加算や乗算の overflow など、非有限の係数を作る操作は `Coefficient must be finite` のようなエラーになります。演算の打ち消しや underflow-to-zero で係数が 0 になる場合は、無効な zero coefficient を保存せず、その項を削除します。

### 🆕 HiGHS と PySCIPOpt の adapter diagnostics progress history ([#945](https://github.com/Jij-Inc/ommx/pull/945), [#948](https://github.com/Jij-Inc/ommx/pull/948))

HiGHS Adapter は HiGHS の logging callback から MIP progress snapshot を記録し、decode の前に termination report を記録するようになりました。これにより、decode が例外を投げる場合でも、最終 status、MIP bounds、gap、feasibility summary、実行時間、version metadata を確認できます。新しい {class}`~ommx_highs_adapter.HighsDiagnosticsAnalyzer` は、direct solve で収集した typed diagnostics と、Experiment から読み出した dictionary のどちらも解析できます。

PySCIPOpt の progress history は、diagnostics に termination report が含まれる場合に synthetic な `TERMINATION` 行を含むようになりました。これにより、別の termination report を重複させずに、`progress_history_records` と `progress_history_df` から最終 solver state も確認できます。

direct solve と Experiment 経由の workflow は{class}`SCIPの診断Reference <ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer>`、HiGHS固有の報告は{class}`HiGHSの診断Reference <ommx_highs_adapter.HighsDiagnosticsAnalyzer>`を参照してください。

### 🆕 top-level root 向け versioned protobuf bytes API ([#989](https://github.com/Jij-Inc/ommx/pull/989))

{class}`~ommx.Instance`、{class}`~ommx.ParametricInstance`、{class}`~ommx.Solution`、{class}`~ommx.SampleSet` に、protobuf version を明示する bytes API を追加しました。legacy な `ommx.v1` protobuf root には `to_v1_bytes()` / `from_v1_bytes(...)`、新しい `ommx.v2` protobuf root には `to_v2_bytes()` / `from_v2_bytes(...)` を使います。first-class な indicator、one-hot、SOS1 制約を含むデータを交換する場合は v2 の API を使ってください。

これらの top-level root にあった version を明示しない `to_bytes()` / `from_bytes(...)` は削除されました。legacy な v1 wire format が必要な場合は `to_v1_bytes()` / `from_v1_bytes(...)` に、新しい正規化済み v2 payload が必要な場合は v2 のメソッドに置き換えてください。

v1 専用 DTO である {class}`~ommx.State`、{class}`~ommx.Samples`、`Parameters` も `to_v1_bytes()` / `from_v1_bytes(...)` を使うようにし、Python の bytes API は対象とする protobuf version を常に名前で示す形に揃えました。

Artifact と Experiment の solve payload は、これらの top-level root を `ommx.v2` payload として保存するようになりました。一方で、既存 Artifact の `ommx.v1` payload layer は引き続き読み込めます。

## 3.0.0 Alpha 7

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a7-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a7)

### 🆕 Experiment record での手動 `solver_input` workflow ([#934](https://github.com/Jij-Inc/ommx/pull/934))

{meth}`~ommx.experiment.Run.open_solve` で、Adapter API ではカバーしていない高度な solver 機能を使うための手動 Solve scope を開けるようになりました。scope 内で `solve.solver_input` から backend solver model を受け取って直接操作し、backend optimizer を実行した後、`solve.decode(...)` を呼ぶと decode された {class}`~ommx.Solution` が Experiment の Solve output として記録されます。手動で設定した adapter option は `solve.log_adapter_option(...)` で記録でき、`store_diagnostics=True` を指定すると `solve.diagnostics` に記録した diagnostics が scope 終了まで収集されます。scope 終了後は {attr}`~ommx.experiment.OpenSolve.terminal_state` から最終 outcome と trace / diagnostics の finalization state を確認できます。

手動Solveの操作と利用条件は {meth}`~ommx.experiment.Run.open_solve` を参照してください。

## 3.0.0 Alpha 6

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a6-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a6)

### 🆕 Adapter 固有の solve diagnostics ([#913](https://github.com/Jij-Inc/ommx/pull/913))

Solver Adapter に、共通の {class}`~ommx.Solution` 結果には入らない backend solver 側の情報を保持するための adapter 固有 diagnostics channel を追加しました。adapter を直接呼ぶ場合は、予約済みの `diagnostics` keyword から {class}`~ommx.adapter.DiagnosticCollector` を {meth}`~ommx.adapter.SolverAdapter.solve` に渡せます。一方、{meth}`~ommx.experiment.Run.log_solve` はこの keyword を内部で管理し、`store_diagnostics=True` が指定された場合に記録された diagnostics を Experiment の各 {class}`~ommx.experiment.Solve` に保存します。Experiment 経由の diagnostics はデフォルトでは無効なので、adapter 側の収集コストは opt-in です。

PySCIPOpt Adapter は、SCIP の `BESTSOLFOUND` と `DUALBOUNDIMPROVED` callback から {class}`~ommx_pyscipopt_adapter.SCIPProgressSnapshot` diagnostics を出力し、`model.optimize()` の後に {class}`~ommx_pyscipopt_adapter.SCIPTerminationReport` を出力するようになりました。termination report には SCIP の status、primal / dual bound、gap、incumbent objective value、node 数、LP / cut / solution counter、primal-dual integral、求解時間、SCIP / PySCIPOpt version metadata が含まれます。typed collector の中身や Experiment から読み出した dictionary は {class}`~ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer` で records または pandas DataFrame に後処理できます。direct collection では OMMX Solution へ decode する前に termination report が記録されるため、infeasible や unbounded の検出などで decode が adapter exception を投げる場合でも呼び出し側で確認できます。

収集・調査の手順は{class}`SCIPの診断Reference <ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer>`、reportの各fieldは{class}`~ommx_pyscipopt_adapter.SCIPTerminationReport`のAPI Referenceを参照してください。

## 3.0.0 Alpha 5

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a5-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a5)

詳細な変更点は上のGitHub Releaseをご覧ください。以下に主な変更点をまとめます。これはプレリリースバージョンです。APIは最終的なリリースまでに変更される可能性があります。

### 🆕 Run 単位の Experiment trace 保存 ([#910](https://github.com/Jij-Inc/ommx/pull/910), [#916](https://github.com/Jij-Inc/ommx/pull/916))

{class}`~ommx.experiment.Experiment`、{meth}`~ommx.experiment.Experiment.with_temp_local_registry`、{meth}`~ommx.experiment.Experiment.fork` が `store_trace=True` を受け取れるようになりました。有効化すると、各 `with experiment.run()` context 内で発生した OpenTelemetry span を capture し、close 済みの {class}`~ommx.experiment.SealedRun` に trace を 1 つ保存します。保存された trace は {attr}`~ommx.experiment.SealedRun.trace` から {class}`~ommx.tracing.TraceResult` として取得でき、commit、load、fork をまたいで保持されます。

詳しい trace workflow、renderer、OpenTelemetry の設定については {mod}`ommx.tracing` を参照してください。

```python
from ommx.experiment import Experiment
from ommx.tracing import render_text_tree
from ommx_highs_adapter import OMMXHighsAdapter

with Experiment.with_temp_local_registry(store_trace=True) as experiment:
    with experiment.run() as run:
        run.log_solve(OMMXHighsAdapter, instance)

loaded = Experiment.from_artifact(experiment.artifact)
trace = loaded.runs[0].trace
if trace is not None:
    print(render_text_tree(trace))
```

保存される payload は OTLP protobuf です。{class}`~ommx.tracing.TraceResult` は exported request を保持し、flatten された `spans` を公開し、`otlp_protobuf()` / `from_otlp_protobuf()` で往復変換できます。text / Chrome trace renderer も `Run`、`solve`、`convert`、`call`、`decode` など domain-oriented な span 名を使い、debug 用の source attribute を隠しつつ instrumentation scope を表示するようになりました。

### ⚠ Experiment attachment は name-indexed API に整理 ([#924](https://github.com/Jij-Inc/ommx/pull/924))

Experiment / Run の attachment は、Experiment config 内の name-indexed table として保存されるようになりました。公開 Python API は名前ベースです: `attachment_names`、`attachment_media_type(name)`、`get_attachment(name)`、`get_json(name)` や `get_instance(name)` などの型付き getter、`get_blob(name)`、`get_with_codec(...)`、`write_attachment(...)` を使います。

```python
loaded = Experiment.from_artifact(experiment.artifact)

for name in loaded.attachment_names:
    print(name, loaded.attachment_media_type(name))
    value = loaded.get_attachment(name)
```

以前の 3.0 alpha で提供していた descriptor-oriented な attachment view は削除しました。これには `Experiment.experiment_attachments` と `SealedRun.attachments` が含まれます。registry-backed descriptor は内部実装に留め、attachment 名、media type、file export name、checkpoint metadata は descriptor annotation ではなく Experiment config に保持します。

### 🆕 Experiment checkpoint と中断 session からの復帰 ([#917](https://github.com/Jij-Inc/ommx/pull/917))

{class}`~ommx.experiment.Experiment` が途中状態を Local Registry の checkpoint として保存するようになりました。{class}`~ommx.experiment.Run` を close すると best-effort に draft checkpoint を書き、Experiment が例外で終了した場合は成功用の Experiment image reference を進めず、failed または interrupted checkpoint を書きます。close 済みの Run は attachment、solve、trace、run parameter を保持し、`KeyboardInterrupt` などで中断された Run も `"failed"` または `"interrupted"` の status として残ります。

catalogの絞り込みは {func}`~ommx.experiment.list_experiments`、Run closeの境界とcheckpointからの復帰は {class}`~ommx.experiment.Experiment`、保存領域の管理は {ref}`Local Registryの整理 <experiment-cleanup-workflow>` を参照してください。

最新の checkpoint から再開するには、元の Experiment image name を {meth}`~ommx.experiment.Experiment.restore_from_checkpoint` に渡します:

```python
from ommx.experiment import Experiment

image_name = "ghcr.io/example/team/experiment:notebook"

try:
    with Experiment(image_name) as experiment:
        with experiment.run() as run:
            run.log_parameter("solver", "highs")
            raise KeyboardInterrupt
except KeyboardInterrupt:
    pass

experiment = Experiment.restore_from_checkpoint(image_name)
assert experiment.image_name == image_name
```

正常に `commit()` された場合は、これまで通り requested image reference だけが publish され、残っている local checkpoint は削除されます。checkpoint Artifact handle や checkpoint image name は Python API には公開せず、ユーザーは元の Experiment image name を覚えておいて復帰します。

### 🆕 Local Registry cleanup ([#919](https://github.com/Jij-Inc/ommx/pull/919))

SQLite-backed Artifact registry をメンテナンスするための Local Registry cleanup command を `ommx` CLI に追加しました。`ommx gc` は Experiment checkpoint refs を含む SQLite refs から到達できない blob を report します。active Experiment write を誤って削除しないよう、grace period より新しい unreachable blob は保護されます。

破壊的な cleanup command はデフォルトでは report のみを行い、`--delete` 指定時だけ registry を変更します:

```bash
ommx prune-anonymous
ommx gc
ommx prune-anonymous --delete
ommx gc --delete
```

通常の report は raw digest ではなく件数とサイズを表示します。低レベルの診断が必要な場合は `--show-digests` を指定してください。

同じ cleanup 操作は Python SDK からも
{func}`ommx.artifact.prune_anonymous` と {func}`ommx.artifact.gc` として
呼べます。どちらもデフォルトでは report-only で、`delete=True` 指定時だけ
registry を変更し、notebook や script で扱いやすい structured report object を返します。

### 🆕 Experiment Attachment の型付き Codec ([#921](https://github.com/Jij-Inc/ommx/pull/921))

新しい {class}`ommx.experiment.attachments.AttachmentCodec` protocol により、Python payload 型を所有するパッケージ側で、その値を Experiment attachment として保存・復元する方法を定義できるようになりました。Codec class は media type と `encode` / `decode` を提供し、OMMX は Experiment-level / Run-level の `log_with_codec` と `get_with_codec` からそれを呼び出します。

独自codecの完全な例は {meth}`~ommx.experiment.Experiment.log_with_codec` を参照してください。外部モデラーのオブジェクト用codecは、その保存形式を所有するパッケージが提供します。

```python
from ommx.experiment import Experiment


class TextCodec:
    media_type = "text/plain"

    @staticmethod
    def encode(value: str) -> bytes:
        return value.encode()

    @staticmethod
    def decode(data: bytes) -> str:
        return data.decode()


with Experiment.with_temp_local_registry() as experiment:
    experiment.log_with_codec(TextCodec, "note", "created outside OMMX")

loaded = Experiment.from_artifact(experiment.artifact)
assert loaded.get_with_codec(TextCodec, "note") == "created outside OMMX"
```

decode の前に保存済み attachment の media type を検証するため、attachment に対して誤った Codec を使った場合は、その Codec の `decode` が呼ばれる前にエラーになります。

### 🆕 Experiment へのファイル添付 ([#922](https://github.com/Jij-Inc/ommx/pull/922))

{class}`~ommx.experiment.Experiment` と {class}`~ommx.experiment.Run` に、OMMX の外で作られた既存ファイルを添付できるようになりました。`log_file` は指定されたファイルを Experiment Artifact の attachment blob としてコピーします。後から復元できるよう元ファイルの basename を metadata として保存し、media type は明示指定された値、または Rust SDK の content-based inference による推定値を使います。推定できない場合は `application/octet-stream` に fallback します。

commit 済み Experiment / Run の読み取りビューには、attachment blob を実ファイルとして書き戻す `write_attachment` も追加しました。binary file-like object を受け取るライブラリに渡したい場合は、既存の `get_blob` の戻り値を `io.BytesIO` で包んで使えます。

```python
import io
from pathlib import Path

from ommx.experiment import Experiment

with Experiment.with_temp_local_registry() as experiment:
    experiment.log_file("input-spreadsheet", "input.xlsx")

loaded = Experiment.from_artifact(experiment.artifact)
spreadsheet_file = io.BytesIO(loaded.get_blob("input-spreadsheet"))
Path("restored").mkdir(parents=True, exist_ok=True)
loaded.write_attachment("input-spreadsheet", "restored/input.xlsx")
```

## 3.0.0 Alpha 4

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a4-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a4)

詳細な変更点は上のGitHub Releaseをご覧ください。以下に主な変更点をまとめます。これはプレリリースバージョンです。APIは最終的なリリースまでに変更される可能性があります。

### ⚠ SQLite-based Local Registry の導入 ([#871](https://github.com/Jij-Inc/ommx/pull/871), [#872](https://github.com/Jij-Inc/ommx/pull/872))

v3 では Artifact のローカル保存実体を SQLite-based Local Registry に整理しました。Artifact の blob は content-addressed storage に保存され、image name から manifest への参照や registry metadata は SQLite で管理されます。従来の disk OCI dir cache を前提にした API は廃止し、Local Registry 上に commit された Artifact を `save` / `push` / `load` する形に統一しています。

この変更と `Experiment` の導入に合わせて、旧 `ArtifactBuilder` は {class}`~ommx.artifact.ArtifactDraft` として整理しました。`ArtifactDraft` は「Local Registry に commit される前の下書き」を表し、commit 後の {class}`~ommx.artifact.Artifact` を `save` / `push` する、という意味論に揃えています。`.ommx` アーカイブは Local Registry へ import / export するための交換用フォーマットです。主な破壊的変更は次の通りです:

- `ArtifactBuilder.new_archive` → {func}`ArtifactDraft.new <ommx.artifact.ArtifactDraft.new>` + 新メソッド {func}`Artifact.save <ommx.artifact.Artifact.save>`。
- `ArtifactBuilder.new_archive_unnamed` → {func}`ArtifactDraft.new_anonymous <ommx.artifact.ArtifactDraft.new_anonymous>` + `Artifact.save(path)`。v2 の unnamed archive は文字通り image name を持たず、読み込み後も `None` として扱われていました。v3 の anonymous Artifact は Local Registry が `<registry-id8>.ommx.local/anonymous:<timestamp>-<nonce>` 形式の image name を自動生成するため、保存・再読込・cleanup の対象として扱えます。
- {func}`Artifact.load_archive <ommx.artifact.Artifact.load_archive>` は移行エラーを投げるようになり、2 つの置換メソッドへ誘導します: {func}`Artifact.import_archive <ommx.artifact.Artifact.import_archive>` (アーカイブを永続 SQLite Local Registry に import する v3 の後継、書き込み副作用あり) と {func}`Artifact.inspect_archive <ommx.artifact.Artifact.inspect_archive>` (registry に書き込まずに manifest + layer descriptors を読む、{class}`ArchiveManifest <ommx.artifact.ArchiveManifest>` を返却)。v2 の `load_archive` は registry 副作用無しで in-place 読み込みする API でした。リネームによって、アップグレード時に静かに registry に書き込まれることを防ぎ、意味論変更を明示します。`ArtifactBuilder.new_archive_unnamed` が生成していた `org.opencontainers.image.ref.name` 注釈のない v2 アーカイブは、`import_archive` が import 時に匿名名を合成して受け入れます (`inspect_archive` は read-only のため synthesis 用の registry が無く、`ArchiveManifest.image_name = None` でそのまま返却します)。
- CLI `ommx push <archive>` / `ommx push <oci-dir>` は廃止 — Local Registry に load してから image name で push する 2 段階フローへ移行してください。
- 新 CLI `ommx prune-anonymous [--delete]` はデフォルトで蓄積した匿名 commit エントリを report し、`--delete` 指定時だけ削除します。
- `ommx.get_image_dir(...)` と CLI `ommx image-dir <name>` を廃止しました。戻り値は v2 disk-cache の `<root>/<image_name>/<tag>/` パスで、v3 SQLite Local Registry の実際の保存先 (blob は content-addressed、ref は SQLite) とは無関係になっており、ユーザーをミスリードしていたため。既存の v2 cache は引き続き `ommx import-legacy` で移行できます。

v2のアーカイブAPIの置き換え先は、移行ガイドの {ref}`アーカイブを開く・作る <13-artifact-api-archive-becomes-an-exchange-format>` を参照してください。

### 🆕 Artifact ベースの実験管理 API: `ommx.experiment` ([#882](https://github.com/Jij-Inc/ommx/pull/882), [#885](https://github.com/Jij-Inc/ommx/pull/885), [#886](https://github.com/Jij-Inc/ommx/pull/886), [#903](https://github.com/Jij-Inc/ommx/pull/903))

実験の入力データ、実行条件、Solver/Sampler の結果を 1 つの OMMX Artifact として記録する `ommx.experiment` モジュールを追加しました。{class}`~ommx.experiment.Experiment`、{class}`~ommx.experiment.Run`、{class}`~ommx.experiment.Solve` を使って、Run ごとの比較パラメータ、attachment、solve 入出力を Local Registry に保存できます。

基本的な記録と保存済み Experiment の読み込みは {class}`~ommx.experiment.Experiment`、fork による派生実験の作り方は {meth}`~ommx.experiment.Experiment.fork` を参照してください。

### 🆕 `Run.log_solve` で solve 入出力と adapter options を記録 ([#902](https://github.com/Jij-Inc/ommx/pull/902))

{meth}`~ommx.experiment.Run.log_solve` を追加しました。`ommx.adapter.SolverAdapter` のサブクラスと {class}`~ommx.Instance` を渡すと、adapter の `solve` を呼び出し、入力 Instance、出力 Solution、adapter クラス名、JSON-serializable な keyword arguments を {class}`~ommx.experiment.Solve` として保存します。

```python
from ommx.experiment import Experiment
from ommx_highs_adapter import OMMXHighsAdapter
from ommx import Instance, Solution

with Experiment() as experiment:
    with experiment.run() as run:
        solution = run.log_solve(OMMXHighsAdapter, instance, verbose=False)
        run.log_parameter("objective", solution.objective)

solve = experiment.runs[0].solves[0]
assert solve.adapter.endswith("OMMXHighsAdapter")
assert isinstance(solve.input, Instance)
output = solve.output
assert isinstance(output, Solution)
assert output.feasible
assert solve.adapter_options == {"verbose": False}
```

adapter options は solve 単位のメタデータなので、Run の比較軸である {meth}`~ommx.experiment.Experiment.run_parameters_df` には入りません。DataFrame に出したい値は、これまで通り {meth}`~ommx.experiment.Run.log_parameter` で明示的に記録してください。

### 🆕 Experiment の fork と lineage ([#905](https://github.com/Jij-Inc/ommx/pull/905))

commit 済みの Experiment から新しい未 commit の Experiment を開始する {meth}`~ommx.experiment.Experiment.fork` を追加しました。fork 先は元の Experiment の attachments、Runs、Solves、Samplings、Run parameters を引き継ぎますが、親 Experiment は変更されません。fork 先で新しい Run や attachment を追加して commit すると、親の manifest descriptor が OCI `subject` として記録されます。

```python
from ommx.experiment import Experiment
from ommx_highs_adapter import OMMXHighsAdapter

loaded = Experiment.load("ghcr.io/jij-inc/ommx/tutorial/experiment:baseline")

with loaded.fork("ghcr.io/jij-inc/ommx/tutorial/experiment:capacity-64") as child:
    with child.run() as run:
        run.log_parameter("capacity", 64)
        run.log_solve(OMMXHighsAdapter, instance, verbose=False)
```

fork は Artifact Manifest を新しく作りますが、Instance / Solution / attachment payload は Local Registry の content-addressed blob を参照するため、同じデータ本体を重複保存しません。fork した Experiment を `save` / `push` すると、親由来の Run や Solve も含む fork 後の Experiment 全体を共有できます。

### 🆕 `Instance.substitute` / `ParametricInstance.substitute` を追加 ([#891](https://github.com/Jij-Inc/ommx/pull/891), [#897](https://github.com/Jij-Inc/ommx/pull/897))

{meth}`~ommx.Instance.substitute` と {meth}`~ommx.ParametricInstance.substitute` を Python から使えるようにしました。決定変数 ID から置換後の {class}`~ommx.Function` への辞書を渡すと、目的関数と有効な制約に現れる決定変数を in-place で代数的に書き換えます。`log_encode` の背後にある一般的な置換機構を直接使えるようになったため、unary encoding や one-hot encoding など独自の変数変換を書けます。

```python
from ommx import DecisionVariable, Instance

x = DecisionVariable.integer(0, lower=0, upper=3)
b = [DecisionVariable.binary(i) for i in (1, 2)]
instance = Instance.from_components(
    decision_variables=[x, *b],
    objective=x,
    constraints={},
    sense=Instance.MAXIMIZE,
)

instance.substitute({0: b[0] + 2 * b[1]})
assert str(instance.objective) == "Function(x1 + 2*x2)"
```

この API はあくまで代数的な書き換えです。置換元変数の `kind` / `lower` / `upper` を、置換後の式に対する制約へ自動変換しません。最適化問題として同値な変換にしたい場合は、domain を保つ encoding を使うか、必要な linking / bound 制約を呼び出し側で追加してください。`ParametricInstance.substitute` では置換後の式に parameter を残せるため、`with_parameters` で具体値を入れる前に記号的な変数変換を適用できます。

## 3.0.0 Alpha 3

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a3-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a3)

詳細な変更点は上のGitHub Releaseをご覧ください。以下に主な変更点をまとめます。これはプレリリースバージョンです。APIは最終的なリリースまでに変更される可能性があります。

### ⚠ `*_df` アクセサがメソッドに変更 + `include=` 追加 + Sidecar DataFrame ([#846](https://github.com/Jij-Inc/ommx/pull/846))

`Instance` / `ParametricInstance` / `Solution` / `SampleSet` のすべての `*_df` アクセサを `#[getter]` プロパティから通常のメソッドに変更しました。プロパティアクセスからメソッド呼び出しに移行する必要があります:

```python
# Before
df = solution.constraints_df

# After
df = solution.constraints_df(kind="regular")
```

ワイドな `*_df` メソッドには `include` 引数が追加され、ラベル系・パラメータ系のカラムをそれぞれ ON/OFF できます。デフォルトの `include=("label", "parameters")` は v2 互換のワイド形を維持します:

```python
solution.decision_variables_df()                       # core + label + parameters
solution.decision_variables_df(include=[])             # core only
solution.decision_variables_df(include=["label"])      # core + label
solution.decision_variables_df(include=["parameters"]) # core + parameters
```

加えて、SoA の label/context store を直接読む 6 種類の long-format / id-indexed sidecar アクセサが追加されました。Alpha 3 では `kind` に `"regular"`（既定値）、`"indicator"`、`"one_hot"`、`"sos1"` を指定できます。

- `constraint_metadata_df(kind=...)` — id-indexed (`name` / `subscripts` / `description`)
- `constraint_parameters_df(kind=...)` — long format (`{kind}_constraint_id` / `key` / `value`)
- `constraint_provenance_df(kind=...)` — long format (`{kind}_constraint_id` / `step` / `source_kind` / `source_id`)
- `constraint_removed_reasons_df(kind=...)` — long format (`{kind}_constraint_id` / `reason` / `key` / `value`)
- `variable_metadata_df()` — id-indexed
- `variable_parameters_df()` — long format

Sidecar の index 名はファミリーごとに qualified (`regular_constraint_id` / `indicator_constraint_id` / `one_hot_constraint_id` / `sos1_constraint_id` / `variable_id`) になっており、別 ID 空間どうしを誤って `df.join()` した場合に `df.head()` 等で気づきやすくなっています。`*_parameters_df` / `*_removed_reasons_df` の行は `(id, key)` 順にソート済み、空の long-format DataFrame もスキーマ列だけ持つ形で返ります。

### ⚠ `removed_reason` カラムを `include=` でゲート ([#796](https://github.com/Jij-Inc/ommx/pull/796), [#847](https://github.com/Jij-Inc/ommx/pull/847))

v2.5.1 までは {meth}`Solution.constraints_df <ommx.Solution.constraints_df>` に `removed_reason` カラムが常に含まれていました。`include=` による初期のゲート化は 3.0.0a2 (#796) で導入され、3.0.0a3 では上記の `kind=` / `include=` / `removed=` dispatch 形に整理されています (#847)。`include=` の `"removed_reason"` フラグでカラムを有効化する形で、これは reason 名と `removed_reason.{key}` パラメータカラムをまとめて制御するユニットフラグです。評価前に削除されていなかった行はそれらのカラムが NA になります。

```python
# Before (2.5.1)
df = solution.constraints_df  # 'removed_reason' カラムを含む

# After (3.0.0a3 — `*_df` はメソッドになりました)
df = solution.constraints_df(kind="regular")  # removed_reason カラムなし
df = solution.constraints_df(include=("label", "parameters", "removed_reason"))
# ↳ removed_reason / removed_reason.{key} が追加（active 行は NA）
```

`kind=` / `include=` の形は {class}`~ommx.SampleSet` でも同じです。{class}`~ommx.Instance` / {class}`~ommx.ParametricInstance` では、`removed=True` を渡すと active と removed の両方が同じ DataFrame に並び、`"removed_reason"` が自動的に有効化されるので、active 行と removed 行を見分けることができます。

### ⚠ 部品型から `to_bytes` / `from_bytes` を削除 ([#845](https://github.com/Jij-Inc/ommx/pull/845))

以下の部品型からバイト列シリアライズを削除しました:

- {class}`~ommx.Function`, {class}`~ommx.Linear`, {class}`~ommx.Quadratic`, {class}`~ommx.Polynomial`
- {class}`~ommx.Parameter`
- {class}`~ommx.NamedFunction`, {class}`~ommx.EvaluatedNamedFunction`, {class}`~ommx.SampledNamedFunction`
- {class}`~ommx.DecisionVariable`, {class}`~ommx.EvaluatedDecisionVariable`, {class}`~ommx.SampledDecisionVariable`

これらのメソッドは元々、Python SDK が独自の protobuf ベースのラッパー層を持っていた時代に Python ↔ Rust 境界を跨ぐたびにシリアライズが必要だったために用意されていたものでした。v3 で全型を PyO3 から直接再エクスポートする方針に切り替わったことでこの境界自体が消え、要素単位のバイト列ラウンドトリップは役目を終えています。label/context storage の整理に合わせて維持し続けるコストも見合わなくなったため、ここで廃止します。永続化やプロセス間でのデータ交換が必要な場合は、これまで通りコンテナ型（{class}`~ommx.Instance` / {class}`~ommx.ParametricInstance` / {class}`~ommx.Solution` / {class}`~ommx.SampleSet`）と evaluate 用の DTO（{class}`~ommx.State` / {class}`~ommx.Samples` / `Parameters`）の versioned bytes API を使ってください。利用できる型では `to_v1_bytes` / `from_v1_bytes` または `to_v2_bytes` / `from_v2_bytes` を使います。

### 🆕 label/context 書き込みスルーラッパー: `AttachedConstraint` / `AttachedDecisionVariable` ([#849](https://github.com/Jij-Inc/ommx/pull/849), [#850](https://github.com/Jij-Inc/ommx/pull/850), [#852](https://github.com/Jij-Inc/ommx/pull/852))

`Instance.add_constraint` / `instance.constraints[id]` と `ParametricInstance` 側の対応するアクセサが、snapshot のコピーではなく親ホストに紐付いた書き込みスルーハンドルを返すようになりました。読み出しはホストから live に取得し、label/context の setter はホスト側 SoA store に直接書き込まれるため、同じ id を指す 2 つのハンドルは常に同じ状態を観測します。

```python
c = instance.add_constraint(x + y == 0)         # AttachedConstraint が返る
c.set_name("budget")                             # instance に書き込まれる
assert instance.constraints[c.constraint_id].name == "budget"
```

書き込みスルー型は 5 種類: {class}`~ommx.AttachedConstraint`, {class}`~ommx.AttachedIndicatorConstraint`, {class}`~ommx.AttachedOneHotConstraint`, {class}`~ommx.AttachedSos1Constraint`, {class}`~ommx.AttachedDecisionVariable`。{class}`~ommx.Constraint` / {class}`~ommx.DecisionVariable` の構造はこれまでと変わらず、モデリング入力（演算子オーバーロードや `Instance.from_components`）に使う snapshot ラッパーとして引き続き利用します。各 `AttachedX` には、ホストへの back-reference を切り離して等価な snapshot を取り出すための `.detach()` が用意されています。

同じ変更の一環として、`instance.decision_variables` の戻り値が `list[DecisionVariable]` (snapshot) から `list[AttachedDecisionVariable]` に変更され、`instance.constraints` や特殊制約アクセサと整合的になりました。

### 🆕 OpenTelemetryベースのトレーシング/プロファイリング ([#816](https://github.com/Jij-Inc/ommx/pull/816), [#823](https://github.com/Jij-Inc/ommx/pull/823), [#826](https://github.com/Jij-Inc/ommx/pull/826), [#828](https://github.com/Jij-Inc/ommx/pull/828), [#829](https://github.com/Jij-Inc/ommx/pull/829))

従来の `log` + `pyo3-log` 経由のPython `logging` ブリッジを廃止し、Rustコアを `tracing` + `pyo3-tracing-opentelemetry` ベースに切り替えて、Python OTel SDKを通じて可視化できるようになりました。

`ommx.tracing` モジュールに2つの入口を用意しています:

- **`%%ommx_trace`** — Jupyterセル単位でスパンツリーとChrome Trace JSONダウンロードリンクを表示するセルマジック
- **`capture_trace` / `@traced`** — 通常のPythonスクリプト／テスト／CIから同じ機能を使うためのコンテキストマネージャとデコレータ

詳しい使い方、独自 `TracerProvider` の設定方法、トラブルシューティングは {mod}`ommx.tracing` を参照してください。

### 🆕 Solver / Sampler Adapter のトレーシング対応 ([#833](https://github.com/Jij-Inc/ommx/pull/833))

OMMX の各 Adapter が solve / sample 1回につき3本の OpenTelemetry スパンを出すようになりました。上記のトレーシングパイプラインから、Adapter が実際に時間を使う3つのフェーズそれぞれの経過時間を計測できます。

- **`convert`** — OMMX の `Instance` からソルバーネイティブな問題への変換
- **`solve`** / **`sample`** — ソルバー／サンプラーへの呼び出し自体
- **`decode`** — 戻ってきた解を `Solution` / `SampleSet` に変換する処理（内部では Rust 側 `evaluate` のスパンがネストされます）

Adapter ごとに異なる tracer 名を使っているので、ツリービューで solver ごとの実行を識別しやすくなっています:

| Adapter | Tracer | Spans |
|---|---|---|
| `ommx-pyscipopt-adapter` | `ommx.adapter.pyscipopt` | `convert` / `solve` / `decode` |
| `ommx-highs-adapter` | `ommx.adapter.highs` | `convert` / `solve` / `decode` |
| `ommx-python-mip-adapter` | `ommx.adapter.python_mip` | `convert` / `solve` / `decode` |
| `ommx-openjij-adapter` | `ommx.adapter.openjij` | `convert` / `sample` / `decode` |

```python
from ommx.tracing import capture_trace, render_text_tree
from ommx_pyscipopt_adapter import OMMXPySCIPOptAdapter

with capture_trace() as trace:
    solution = OMMXPySCIPOptAdapter.solve(instance)

print(render_text_tree(trace))  # convert / solve / decode が所要時間付きで表示される
```

スパンは標準の OpenTelemetry API 経由で発行されるため、`TracerProvider` が設定されていなければ no-op となり、トレーシングを使わないユーザーには実行コストがかかりません。

### 🆕 `Function.evaluate_bound` を Python から利用可能に ([#831](https://github.com/Jij-Inc/ommx/pull/831))

{class}`~ommx.Function` に {meth}`Function.evaluate_bound <ommx.Function.evaluate_bound>` が追加され、各変数の区間を与えると関数値の範囲を含む {class}`~ommx.Bound` を返せるようになりました。Python 側で実行可能領域の事前解析や簡単な presolve を行う際に利用できます。

```python
from ommx import Function, Linear, Bound

f = Function(Linear(terms={1: 2}, constant=3))  # 2*x1 + 3
b = f.evaluate_bound({1: Bound(0.0, 2.0)})
# b.lower == 3.0, b.upper == 7.0
```

評価は単項式ごとに行って和を取るため、真の値域に対して sound な over-approximation にはなりますが、同じ変数を持つ複数の項がある場合は一般に tight ではありません（区間演算における dependency problem）。`bounds` に含まれていない変数 ID は unbounded として扱われます。

## 3.0.0 Alpha 2

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a2-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a2)

詳細な変更点は上のGitHub Releaseをご覧ください。以下に主な変更点をまとめます。これはプレリリースバージョンです。APIは最終的なリリースまでに変更される可能性があります。

### ⚠ `Constraint.id` フィールドの削除 ([#806](https://github.com/Jij-Inc/ommx/pull/806))

{class}`~ommx.Constraint` およびその派生型 ({class}`~ommx.IndicatorConstraint` / {class}`~ommx.OneHotConstraint` / {class}`~ommx.Sos1Constraint` / {class}`~ommx.EvaluatedConstraint` / {class}`~ommx.SampledConstraint` / `RemovedConstraint`) から `id` フィールド（および `.id` getter、`set_id()`、`id=` コンストラクタ引数）が削除されました。制約IDは {meth}`Instance.from_components <ommx.Instance.from_components>` に渡す `dict[int, Constraint]` のキーとしてのみ保持されます。

```python
# Before (2.5.1)
c = Constraint(function=x + y, equality=Constraint.EQUAL_TO_ZERO, id=5)
Instance.from_components(..., constraints=[c], ...)

# After (3.0.0a2)
c = Constraint(function=x + y, equality=Constraint.EQUAL_TO_ZERO)
Instance.from_components(..., constraints={5: c}, ...)
```

グローバル ID カウンタ（`next_constraint_id` 等）や制約単体の `to_bytes` / `from_bytes` も削除されています。詳細および移行手順は [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) を参照してください。

### 🆕 特殊制約型の整備 ([#789](https://github.com/Jij-Inc/ommx/pull/789), [#790](https://github.com/Jij-Inc/ommx/pull/790), [#795](https://github.com/Jij-Inc/ommx/pull/795), [#796](https://github.com/Jij-Inc/ommx/pull/796), [#798](https://github.com/Jij-Inc/ommx/pull/798))

通常制約に加えて以下の3種類の特殊制約を、すべて第一級の制約型として `Instance.from_components` に `indicator_constraints=` / `one_hot_constraints=` / `sos1_constraints=` として渡せるようになりました。{class}`~ommx.Solution` / {class}`~ommx.SampleSet` でも、{meth}`~ommx.Solution.constraints_df` を `kind=` で切り替えるだけで参照できます。

- {class}`~ommx.IndicatorConstraint` — バイナリ変数による条件付き制約 (新規追加)
- {class}`~ommx.OneHotConstraint` — 従来 `ConstraintHints.OneHot` として扱われていた one-hot 制約
- {class}`~ommx.Sos1Constraint` — 従来 `ConstraintHints.Sos1` として扱われていた SOS1 制約

具体的な使い方と評価結果の参照については {class}`~ommx.IndicatorConstraint`・{class}`~ommx.OneHotConstraint`・{class}`~ommx.Sos1Constraint`、Indicator 制約を含む active / inactive の扱いについては [候補を評価して結果を判断する](../book/evaluate_and_interpret.md) を参照してください。

これに伴い旧 API である `ConstraintHints` / `OneHot` / `Sos1` クラス、`Instance.constraint_hints` プロパティ、PySCIPOpt Adapter の `use_sos1` フラグは削除されています。

### 🔄 numpy スカラ型のサポート ([#794](https://github.com/Jij-Inc/ommx/pull/794))

{class}`~ommx.Function` のコンストラクタが `numpy.integer` および `numpy.floating` を受け付けるようになりました。v2.5.1 では `Function(numpy.int64(3))` は `TypeError` になっていました。

## 3.0.0 Alpha 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a1)

詳細な変更点は上のGitHub Releaseをご覧ください。以下に主な変更点をまとめます。これはプレリリースバージョンです。APIは最終的なリリースまでに変更される可能性があります。

### `ommx` および `ommx.artifact` 型の完全なRust再エクスポート ([#770](https://github.com/Jij-Inc/ommx/pull/770), [#771](https://github.com/Jij-Inc/ommx/pull/771), [#774](https://github.com/Jij-Inc/ommx/pull/774), [#775](https://github.com/Jij-Inc/ommx/pull/775), [#782](https://github.com/Jij-Inc/ommx/pull/782))

Python SDK 3.0.0は完全にRust/PyO3ベースになります。
2.0.0ではコア実装がRustで書き直されましたが、互換性のためにPythonラッパークラスが残されていました。3.0.0ではそれらのPythonラッパーを完全に削除し、`ommx` およｂ `ommx.artifact` の全型がRustからの直接再エクスポートとなり、`protobuf` Pythonランタイム依存も排除されます。また旧来PyO3実装へのアクセスを提供していた `.raw` 属性も廃止されました。

### Sphinxへの移行、ReadTheDocsでのホスティング開始 ([#780](https://github.com/Jij-Inc/ommx/pull/780), [#785](https://github.com/Jij-Inc/ommx/pull/785))

v2ではSphinxベースのAPI ReferenceとJupyter Bookベースのドキュメントがそれぞれ[GitHub Pages](https://jij-inc.github.io/ommx/ja/introduction.html)でホストされていましたが、v3ではSphinxに完全移行し、[ReadTheDocs](https://jij-inc-ommx.readthedocs-hosted.com/en/latest/)でホスティングを開始しました。GitHub Pagesは2.5.1の段階のドキュメントが引き続きホストされますが、今後の更新はReadTheDocsのみで行われます。
