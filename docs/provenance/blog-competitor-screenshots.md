# Competitor app screenshots for blog posts

Noura's comparison articles and alternatives guides show application interface screenshots for 25 products. Every image is stored as WebP under `apps/website/static/blog/apps/`.

## Processing

On 2026-12-20, we downloaded the source images listed below, flattened any alpha channel onto white, preserved each image's aspect ratio, scaled widths above 1920 px down to 1920 px with Lanczos resampling, and encoded them with `cwebp -quiet -q 88 -m 6`.

Two images required cropping to remove surrounding marketing text or extra frame margins:

- **Standard Notes (`standard-notes.webp`)**: cropped from `1170x658` to `(48, 142, 1122, 658)` (`1074x516`) to remove the Flathub headline banner above the app window
- **Tana (`tana.webp`)**: cropped from `3840x2160` to `(220, 180, 3620, 1980)` (`3400x1800`) before scaling to `1920x1016` to tighten the colored backdrop around the window
- **Evernote (`evernote.webp`)**: cropped from `1920x1200` to `(100, 316, 1864, 1200)` (`1764x884`) to remove the Mac App Store marketing headline banner above the app window
- **OneNote (`onenote.webp`)**: cropped from `1920x1200` to `(190, 200, 1730, 1185)` (`1540x985`) to remove the Mac App Store marketing headline banner above the app window
- **Apple Notes (`apple-notes.webp`)**: cropped from `1960x1102` to `(300, 24, 1692, 1012)` (`1392x988`) to give a balanced wallpaper margin around the macOS Notes window
- **Typora (`typora.webp`)**: flattened onto white and cropped from `1424x1344` to `(68, 22, 1352, 1226)` (`1284x1204`) to trim excess outer shadow margin

## Sources and destinations

All 25 files live at `apps/website/static/blog/apps/<slug>.webp`.

| Slug | App | Owner or project | Source URL | Dimensions | Size | SHA-256 |
|---|---|---|---|---|---|---|
| `trilium` | Trilium Notes | TriliumNext | https://raw.githubusercontent.com/TriliumNext/Trilium/main/docs/app.png | 1920x1315 | 115.6 KB | `8f3e78d24905f2f3382ba8e334143bb7089c87d8a8892977c9d22df6b678985f` |
| `obsidian` | Obsidian | Dynalist Inc. / Obsidian (via Flathub `md.obsidian.Obsidian`) | https://dl.flathub.org/media/md/obsidian/Obsidian/cf7bc04e771397dee717a90628eeba9d/screenshots/image-1_orig.png | 1920x1018 | 198.6 KB | `b7e27275a2e6f4bb5575b8fca2b910b59abf18a387851dce041c26eefaac73fb` |
| `notion` | Notion | Notion Labs, Inc. | https://images.ctfassets.net/spoqsaf9291f/26L2u02khHbPx6f5RnEXvs/55a5312240f8c09a40401af792d70d0f/docs.png | 1920x1300 | 47.2 KB | `6e39fdff66a7b663cb61c28901d4450b4bea8d8e15d0c8c1543a6569c657a9ce` |
| `joplin` | Joplin | Laurent Cozic / Joplin | https://raw.githubusercontent.com/laurent22/joplin/dev/Assets/WebsiteAssets/images/home-top-img-4x.webp | 1920x1170 | 101.9 KB | `097b7194238df50537045cf72ea8cdd1e0e879bb80e318407e2f4d51dd990481` |
| `logseq` | Logseq | Logseq, Inc. (via Flathub `com.logseq.Logseq`) | https://dl.flathub.org/media/com/logseq/Logseq/e9fd7754757f106ceb422f684122ed63/screenshots/image-1_orig.png | 983x847 | 29.5 KB | `19039fc1f822587548fe7f1c8fb5ccbedc7d88eb9fc58d10c5a95edb5caef5bf` |
| `clickup` | ClickUp | Mango Technologies, Inc. / ClickUp | https://images.ctfassets.net/w8fc6tgspyjz/5yQAOTcCvxz6T4kdjZMsna/c7d46dc9b52f333f4cd4faa041356af1/task_-_hero.png | 1920x1280 | 81.0 KB | `80a1fc6d9a27ff27ffab332f69ef8b3cfdca951e8a8178056bda4dc3d448a928` |
| `appflowy` | AppFlowy | AppFlowy-IO | https://github.com/user-attachments/assets/ae0cadf2-bb6f-496e-8f84-4916dce1fa62 | 1920x1110 | 84.6 KB | `90710ddc1149938e60c006c5f3ab5ecbc9824717e0a54469db532a21f8752b75` |
| `affine` | AFFiNE | Toeverything (community theme preview by EiraWalker) | https://raw.githubusercontent.com/EiraWalker/affine-catppuccin-mocha/main/docs/preview.png | 1440x1000 | 61.5 KB | `53421e7048ec67413f55e4941ae131dc44d1738a3c55851099f096c8b808295c` |
| `anytype` | Anytype | Any Association / Anytype (via Flathub `io.anytype.anytype`) | https://dl.flathub.org/media/io/anytype/anytype/79aac6774bbeabf1730fb77c28117a84/screenshots/image-2_orig.png | 1878x1048 | 75.1 KB | `d74f8b78bb4661a018322c1db4618e1a7016678bda6d21d2ab1083e2b5906e93` |
| `siyuan` | SiYuan | Yunnan Liandi Technology / siyuan-note | https://raw.githubusercontent.com/siyuan-note/siyuan/master/screenshots/feature0.png | 1920x1116 | 133.8 KB | `c5ab20fd9986187fc539abee23da9544061b513072bbe340e932b250d8ae7e20` |
| `zettlr` | Zettlr | Hendrik Erz / Zettlr | https://raw.githubusercontent.com/Zettlr/Zettlr/master/resources/screenshots/zettlr_view.png | 1419x906 | 156.4 KB | `6537106d53e94aa0d4f0efb03857973f46f7ebfdc17a541ce88b4cd71e71f9ee` |
| `notesnook` | Notesnook | Streetwriters | https://notesnook.com/assets/static/hero-image-dark-6.Cos6t7z5.png | 1920x1204 | 136.0 KB | `9e6dfadc4b4e3e1668d98fda9930362b810b52dff47e7472abb286d9d1111e37` |
| `standard-notes` | Standard Notes | Standard Notes / Proton (via Flathub `org.standardnotes.standardnotes`) | https://dl.flathub.org/media/org/standardnotes/standardnotes/e44dc2f1e94c44994db2bed0f4e89c27/screenshots/image-1_orig.png | 1074x516 | 76.2 KB | `e95139ab95564387e0bd8a5c1084a3692ec95b2d3701a85ec79696ff195305ea` |
| `bookstack` | BookStack | Dan Brown / BookStack | https://www.bookstackapp.com/images/screenshots/page-view.png | 1920x1049 | 155.9 KB | `e0db0111980c159b66e5cd2be95ef28d0b6a8b32154559fe92ecbec9173e39cf` |
| `coda` | Coda | Coda Project, Inc. | https://cdn.sanity.io/images/2epdaewr/production/198748cb2ccc135be1b8e9d8f59a05987299ded1-2272x1520.png | 1920x1285 | 88.7 KB | `85bc92a3ac694f971a51f1902f46d08a1b416e7b381765710e07efadce82bfd6` |
| `capacities` | Capacities | Capacities GmbH | https://capacities.io/_ipx/f_webp&q_82&s_1920x1204/landing-sections/hero/desktop-daily-note-agenda.webp | 1920x1204 | 74.4 KB | `29aedffc73f1a56fc75ecce21ae4d1333679a5967b6384110d7470b7a27ed9ce` |
| `bear` | Bear | Shiny Frog Ltd. | https://bear.app/images/home/hero_mac@2x.jpg | 1920x1403 | 91.6 KB | `84562e3f55897f717d056324ea58e1ce410aefead42eb62ca49e4e382cc61a6f` |
| `craft` | Craft | Craft Docs Ltd. | https://www.craft.do/_image/width=1920,quality=85,format=auto/_astro/hero-screenshot-desktop-full-new.BzMrZCp2.png | 1920x781 | 93.1 KB | `63c44da70e643fb99aa5e91c5be6f077ed7a9558fee9eaddaecb96c58a945247` |
| `tana` | Tana | Tana, Inc. | https://eyl4fkc8ens6x2hl.public.blob.vercel-storage.com/tana/images/comments-b8557eb1.png | 1920x1016 | 98.6 KB | `8aadf5159665c5c8e06eb43947f9531a12cec9836bad15f4b856b2b7a7f20a8c` |
| `roam-research` | Roam Research | Roam Research, Inc. (community theme preview by Ian Jones) | https://raw.githubusercontent.com/theianjones/roam-research-themes/master/images/zenithdecker.png | 1912x1044 | 179.3 KB | `78e2d8452ba2934bb46bff6547f5f0e0f3380a371a543b338f6b24b6aaef9a49` |
| `evernote` | Evernote | Evernote / Bending Spoons (via Mac App Store CDN) | https://is1-ssl.mzstatic.com/image/thumb/PurpleSource211/v4/ec/c4/8d/ecc48d4a-645a-39d7-f067-0474aafbea07/01.png/1920x1200bb.png | 1764x884 | 105.0 KB | `9e876e15253b8387dca51b0768579e6f5355265e3dc0f4b9ca4fba5edad76cea` |
| `onenote` | Microsoft OneNote | Microsoft Corporation (via Mac App Store CDN) | https://is1-ssl.mzstatic.com/image/thumb/PurpleSource126/v4/53/cf/ea/53cfeae5-cfdd-c4cb-d9b0-a6038f3d47c3/dffba695-9d5c-475b-9cf8-985d2774640f_ON_Mac_Value_1.png/1920x1200bb.png | 1540x985 | 95.7 KB | `146d60e8480f43c9cc4c008c05162c5588fe8491bd49c92db1b544ce7d78d4c5` |
| `apple-notes` | Apple Notes | Apple Inc. (Apple Newsroom, macOS Sequoia) | https://www.apple.com/newsroom/images/2024/06/macos-sequoia-takes-productivity-and-intelligence-on-mac-to-new-heights/article/Apple-WWDC24-macOS-Sequoia-Notes-Math-Notes-Calculator-240610_big.jpg.large_2x.jpg | 1392x988 | 47.6 KB | `3b0a060a22ed1dbc0f8d06a5ed4ad0ba121231e3cba945da26bcb46f3dc68a90` |
| `typora` | Typora | Typora | https://typora.io/img/new/toc.png | 1284x1204 | 63.9 KB | `318e51cb0357f3383346e81a3f2a8d1d19956f6c061f1d0a58625aedcc104105` |
| `upnote` | UpNote | UpNote | https://getupnote.com/static/images/main.png | 1252x811 | 77.9 KB | `4c18e5cc6d708095cb25ec0307998b534a1504abe14f6b11dd3fe15f28c834ec` |

## Notices

Each screenshot depicts third-party software owned by the listed project or company, and product names and interfaces remain trademarks or copyrighted works of their respective owners. `affine.webp` and `roam-research.webp` come from public community theme repositories on GitHub because neither project publishes a clean desktop UI screenshot in its main README or marketing homepage without banner overlays; replace them with default-theme captures if a clean official source becomes available.

Noura's blog displays these screenshots for editorial comparison and product identification under fair use. The MIT license does not cover these third-party images, and we do not redistribute them as part of the desktop application or SDK.

## Verification

We converted the final WebP files into contact sheets and inspected all 25 images on 2026-12-20 to confirm each shows a readable application interface with no cookie banners, error pages, or headline overlays.
