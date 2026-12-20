![vac-sim running in Chromium, showing a coverage sweep and a 3D camera orbit](media/demo.gif)

# vac-sim · 로봇청소기 시뮬레이터

▶ **바로 써 보기 / Try it now:** 저장소 오른쪽 About의 링크를 눌러 주세요 (see the About link of this repository).

추정치이며 실제 제품 성능을 보증하지 않습니다. 제조사 실측이나 실제 매장 시연을 대체하지 않아요. / Estimates only; this does not replace manufacturer measurements or an in-store demo, and actual product performance is not guaranteed.

## 한국어

"이 로봇청소기, 이 집에서 몇 %나 닦을까?"를 사기 전에 미리 보는 도구예요. 평면도에 가구·문턱·러그·전선 구역을 놓고, 로봇 크기(지름·높이·문턱 등반·청소 폭)를 넣으면 3D로 청소 경로와 히트맵을 보여 주고 **잘 청소돼요 / 일부 미청소 / 못 들어감** 판정과 원인 1개·해결 1개를 알려 줘요.

1. 첫 화면의 합성 샘플 아파트에서 청소가 바로 시작돼요. 드래그로 회전, 휠로 확대, 2D 평면 보기도 있어요.
2. **A로 고정**을 누른 뒤 다른 프리셋(원형/D형/소형)이나 치수를 바꾸면 청소율과 시간을 A와 비교해요.
3. **평면도 편집**으로 가구 배치·소파 하부 높이·문턱 높이를 바꿔 보세요.
4. **저장/불러오기**는 JSON 파일로만 오가요. 서버·계정·추적이 없고 모든 계산은 브라우저 안에서 해요.

프리셋 수치는 근사값이며 직접 수정할 수 있어요.

## English

A Korean-first robot vacuum simulator for comparing body size, furniture clearance and cleaning routes. The first visit starts partway through a run in a synthetic three-room apartment. The GIF above was recorded from the release build.

## Try it

1. **Watch the sweep.** Mint indicates swept floor. Brighter shades are more recent. The dial predicts the final cleaning percentage while the timeline shows progress. Pause, scrub, change speed or rewind to the start.
2. **Explore the map.** Drag the 3D view to orbit. Use the wheel or +/− to zoom, the framing button to reset and 2D for a floor plan. Devices without WebGL2 automatically use Canvas 2D.
3. **Compare robots.** Select **A로 고정** to retain the current prediction, then choose a different preset or edit a measurement. The comparison shows both percentages and estimated minutes. Try changing the climb limit from 15 to 14 mm in the sample.
4. **Edit the layout.** **평면도 편집** pauses playback and switches to a top view. Palette buttons add items in the center. Drag to move, or use the item list and numeric fields for exact positions and sizes. Use **90° 회전** to rotate. Set **하부 높이** for furniture, or **높이** for thresholds and rugs. **편집 완료** returns to the simulation.
5. **Keep a copy.** **저장** downloads the layout as JSON. **불러오기** replaces the current layout and clears the comparison. The sample reset also replaces the layout. Reloading the page discards edits.

All presets are approximate and editable. Dimensions are in millimetres.

| Preset | Body width | Height | Climb limit | Cleaning width |
| --- | ---: | ---: | ---: | ---: |
| Round | 350 | 95 | 20 | 330 |
| D-shaped | 340 | 90 | 18 | 340 |
| Compact | 280 | 80 | 15 | 270 |

## How the estimates work

The pure Rust core samples candidate positions every 50 mm and tests clearance against the room perimeter and obstacles. Adjacent rooms share open edges. Add walls along those edges and leave gaps for doors. The first available position in the first room is the starting point, with a fallback to the first available position elsewhere.

- Round models use circular clearance. The D model uses a conservative square envelope. A robot can pass at exactly its height or climb limit. Grid alignment can still close a narrow passage.
- Zigzag alternates sweep directions. Wall-follow traces inward contours. Both use shortest walks to connect segments. Random mode uses seeded turns for repeatable comparisons. Planning work is bounded for complex layouts.
- Coverage counts unique swept grid cells divided by eligible floor cells. Walls, cables, no-go zones, plant pots and solid bases are excluded. Floor under furniture with a positive gap remains eligible even if the robot is too tall. The brush footprint is a grid approximation.
- An unreachable room takes priority over the percentage. Otherwise, 95% or more is a good result. The explanation highlights a single likely constraint. Time assumes 0.2 m/s with no breaks, charging or extra turning time.

The model omits furniture-leg geometry, traction, sensors and product-specific navigation. Use it to compare layouts and spot potential conflicts.

## Local data and privacy

The browser runs the simulation, editing and rendering in Rust via wasm-bindgen and web-sys. There is no backend, analytics, external asset loading or persistent browser storage. The only hand-written JavaScript starts the generated module. A Trunk hook masks build-directory prefixes in WASM and embeds the bytes into the loader so the CSP can enforce `connect-src 'none'`.

Files contain only an `items` array. Each item has a `kind`, top-left `x` and `y`, dimensions `w` and `h`, a clearance or rise `mm`, and a clockwise quarter-turn count `turn`. Imports are limited to 64 KiB, 80 items and a 12,000 × 9,000 mm workspace. Keep exported layouts private.

## Build and verify

Use stable Rust with rustfmt, Clippy and the `wasm32-unknown-unknown` target, Trunk (tested with 0.22.2), Python 3 available as `python`, Bash and Git. Build tools may need network access on first use.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
trunk build --release
bash tools/privacy_check.sh
```

For local preview, run `trunk serve --release` and open the printed origin at `/vac-sim/`. The production site is the contents of `dist/` hosted at that same URL prefix. No application server is required.

The privacy check scans tracked and non-ignored untracked sources for suspicious filenames, credentials, machine paths and identifying location or contact details. It is a heuristic. Review changes and captured media before publication.

## GitHub Pages

The workflow runs checks and uploads the built site on push. Deployment runs from `main`. The public repository deploys to GitHub Pages through GitHub Actions.

MIT licensed. See [LICENSE](LICENSE).
