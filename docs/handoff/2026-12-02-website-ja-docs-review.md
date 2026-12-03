# Website Japanese documentation audit and revision (2026-12-02)

Full audit and revision of the Japanese documentation under
`packages/website/content/ja/docs/` (all 30 Markdown chapters and their
`.meta.ts` files), light consistency fixes in `packages/website/site/copy/ja.ts`
and `packages/website/playground/copy.ts`, plus four factual fixes in the
English docs where existing text contradicted the implementation.

## Style and terminology conventions applied

- **Body tone**: Standard Japanese technical documentation prose (です・ます調),
  replacing overly colloquial or literal translations (`入れる` →
  `インストールする`, `断る` → `拒否する`, `鳴らす` → `再生する`, `尋ねる` →
  `問い合わせる`, `勧める` → `提示する`, `交渉` → `ネゴシエーション`,
  `声の下で` → `発話中に`, `〜の隣に` → `〜と同じフォルダに`, etc.).
- **Metadata `.meta.ts` descriptions**: Plain/declarative style (常体 or 体言止め),
  separate from body prose; trimmed unnecessary qualifiers (e.g., `簡潔な` on
  `reference`) and fixed ungrammatical wording.
- **Titles and card link headings**: Removed trailing `。` from `index.meta.ts`
  and `index.md` card link headings.
- **Katakana prolonged sound marks (`ー`)**: Kept words that were already
  consistent (`レイヤー`, `エンコーダー`, `デコーダー`, `マルチプレクサー`,
  `アンカー`, `ユーザー`, `コンピューター`, `シェーダー`, etc.) untouched;
  unified previously mixed words without `ー` (`フォルダ`, `ブラウザ`,
  `エントリ`, `ポインタ`, `コンテナ`, `フィルタ`, `パラメータ`, `サーバ`,
  `レンダラ`, `アダプタ`, `ドライバ`, `ビューア`, `ライブラリ`, `コンパイラ`).
- **Context-sensitive distinctions**:
  - `エディタ` (code/text editors such as VS Code or Monaco) vs `エディター`
    (Celesta desktop editor / Web エディター).
  - `リップシンク` (technical sync features/data such as `loadLipSync()`,
    `LipSyncTrack`, VOICEVOX/AivisSpeech) vs `口パク` (visual character mouth
    movement and introductory copy).
- **Unified terms**: `既定` / `既定値`, `不透明度`, `チャプター`,
  `フォント` / `ベースライン` / `グリフ`, `マルチプレクサー`, `台詞`,
  `構文ハイライト付きコード`, React `props` as `props`, `描画レイヤー`
  (for visual layers), `取り下げ（yank）` vs `撤回（withdrawn）`,
  `セキュリティアドバイザリー`, `再生ヘッド`, `ルーラー`, `キャレット`,
  `スキャン`, `スクラブ`, `親シーケンス`, `ピクセル`, `エンコード`, `光彩`,
  `ブレンドモード`, `映像エンコーダー`, `終了コード`, `標準エラー出力`.
- **Formatting**: Joined hard line breaks inside Japanese paragraphs; unified
  menu arrows to `→`, ASCII slashes to `/`, bold labels for English desktop UI,
  inline backticks around API/CLI identifiers, and half-width spacing around
  ASCII/numbers.

## Notable content and accuracy fixes

- `packages/website/content/ja/docs/02-(guides)/05-text-fonts.md`: Synced
  `<Font google="..." />` examples (`weights`, `subsets`, `text`), caching and
  offline behavior, `googleFont()` in `prepare()`, and the missing
  `### Google Fonts のライセンス` section from the English guide.
- Fixed mistranslations and omissions across chapters, including:
  - `01-(getting-started)/03-preview.md`: reversed antecedent on `required: true`
    / locked / keyframed rows (L245), wrong table reference (L560), reversed
    top-left edge example (L170), `written once` (L429), and `perspective` 3D
    rotation phrasing.
  - `02-(guides)/04-layout.md`: `Visual layers` (`映像のレイヤー` →
    `描画レイヤー`) and `is still drawn`.
  - `02-(guides)/06-media.md`: `takes them as times` (duration `Time` value, not
    timestamp).
  - `02-(guides)/07-dialogue.md` & `03-(reference)/01-reference.md`: `line` /
    `gap` (`行` / `行間` → `台詞` / `次の台詞までの間`), missing guide links on
    `Callout` and `MediaFrame`, `Counter`, and `Group` scope wording.
  - `02-(guides)/09-export.md`: `publishing the video`, TikTok 1080p / file-size
    limits, broken subject/predicate sentence on image muxers, and
    `Math.random()` classification.
  - `04-(packages)/01-(math)/02-math-noise.md`: `gain` definition (amplitude
    multiplier, not weakness).
  - `04-(packages)/03-voicevox.md`: `revision` cache invalidation (not
    disabling lines).
  - `05-(more)/05-plugins.md`: paragraph order in the shared-memory section,
    determinism sentence placement, `rejects`, `textures a material is drawn
    without`, and component language wording.
  - `05-(more)/06-headless-linux.md`: modifier order on Ubuntu 22.04 container,
    `optional` vs required phrasing, and `withdrawn` vs `yanked`.
- **English documentation factual fixes** (matched in Japanese):
  - `packages/website/content/en/docs/02-(guides)/01-animation.md` and
    `packages/react/src/motion-blur.ts`: aligned `<Trail>` copy isolation (and
    its TSDoc) with isolated `<Group>` rendering
    (`packages/react/src/source-chain.ts` and `04-layout.md`), and removed the
    duplicate `## Hold a scene at one frame` section.
  - `packages/website/content/en/docs/02-(guides)/09-export.md`: updated browser
    export limitation from `animated audio automation` to `audio pitch and
    preservePitch` (`packages/web/src/audio-support.ts` and `06-media.md`).
  - `packages/website/content/en/docs/05-(more)/06-headless-linux.md`: aligned
    `celesta plugin audit` launch-check behavior with `05-plugins.md` and
    `crates/cli/src/commands/registry.rs`.
- **Review follow-up refinements**: removed over-enumerated `drawn_props` names
  in `05-plugins.md`, restored linear fade step (`同じ幅ずつ`) for `<Trail>`,
  tightened trusted-project scope in the four plugin NOTE blocks, distinguished
  warning codes from error codes in `09-export.md`, specified `report` on
  `matchVoiceLevels` in `01-reference.md`, restored `variant="plain"` in
  `06-media.md`, fixed `s.note` / `CELESTA_PLUGIN_PATH` in `06-score.md`,
  clarified `onWarning` per-feature notification in `05-lottie.md`, unified
  `台詞プラン`, fixed subject grammar in `03-preview.md` L616, and fixed
  `"private": true` JSON syntax in `02-create-project.md`.

## Checks

- `pnpm --dir packages/website test`: all 9 test files (57 tests) and test
  TypeScript checks pass.
- `pnpm --dir packages/website check`: `makit check` passed with 0 issues.
- `git diff --check`: clean.
- Cross-file audit script verified EN/JA heading and fence parity across all 30
  chapters, zero broken internal `#anchor` links, and consistent terminology.
