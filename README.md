# Card Intake

Import camera cards to a NAS, or to this computer on trips, one folder per shoot, and open each shoot in its own Lightroom Classic catalog.

Built for this workflow: Sony ARW → NAS over 10 GbE → Lightroom Classic (+ DxO PureRAW, Pixel Cake) → finished JPEGs in Immich.

> Status: built on Windows and in regular use there with a NAS, card readers and Lightroom Classic; the import engine is shared with macOS. The macOS app still needs end-to-end validation with configured hardware and Lightroom.

## What it does

- **Import a card** to `\\NAS\photos\2026\2026-11-02_Yosemite\`: one folder per capture date, four files at once, every copy read back and compared with the card (xxHash64). Photo XMP and Sony clip XML sidecars travel with their files, and a stopped import can resume.
- **Rate raws**: each proprietary raw gets an initial star rating in an XMP sidecar, from in-camera protection, the camera's own rating, or its ISO and shutter speed.
- **Track cards and cameras**: a shutter count history per camera, shared through the NAS; a CFexpress card's health log and serial number, read from the card itself.
- **Open in Lightroom**: one catalog per shoot or per trip, made from a template on this computer. A plug-in the app installs adds new raws and DxO DNGs in place from the NAS. **Finish** stores the catalog on the NAS; **Reopen** brings it back.
- **Deliver**: copies the finished JPEGs that are new, with their current Lightroom stars, into a folder of finished photos, and can ask Immich to rescan.
- **Trips**: without the NAS, import to this computer and to backup drives, and **Send to NAS** later.

## Folder layout on the NAS

```
\\NAS\photos\
  2026\
    2026-11-02_Yosemite\
      DSC03518.ARW, .xmp          originals + Lightroom edits
      DSC03518_DxO.dng            DxO PureRAW output, next to its ARW
      video\
        4k30\                     clips by spec, each with its Sony XML and proxy
        8k30\, 4k60\, 1080p60\    ...
        4k120-30\                 slow motion: shot at 120 fps, saved at 30
      profile\
        <SHA-256>\CAMSET01.DAT    a new camera settings version, under its original name
      topix\                     Lightroom JPEGs (choose any export folder names)
      final\                     PixCake JPEGs
      .card-intake-delivered.json the names Deliver gave each photo, and when
      _catalog\                   the shoot's Lightroom catalog once finished, or trip.txt naming its trip
    _trips\
      2026-11-03_Japan\           a finished trip catalog holding several shoots
  .card-intake\shutter.sqlite    the shared shutter count history

\\NAS\Picture\MyPhoto\              finished photos only: Immich's external library
  2026-11-02_Yosemite\             one folder per shoot, filled by Deliver
```

A clip's spec folder is its size and frame rate, from its Sony XML or ExifTool; a clip neither can read goes in `video` itself.

Lightroom Classic can't open catalogs on a network drive, so a catalog stays on this computer while you edit (`Pictures\Lightroom\Card Intake` by default). **Finish** copies it with its Smart Previews and AI mask data to `_catalog` (or `_trips`), reads every copied file back, and then removes the local copy.

## Import a card

1. Under **NAS folder**, enter the share's path (`\\NAS\photos` or a mapped drive) and **Save**. **Check** makes sure the folder exists, is on a network share, takes a 64 MB test file that reads back identical, has free space, and looks like the photo share.
2. Insert a card. The app finds `DCIM`, `M4ROOT/CLIP` and `PRIVATE/M4ROOT/CLIP`. Tick the capture dates and name the shoots; the paths shown are the destinations. A new card or camera asks for **Register** or **Not mine** first.
3. Leave **Check every file after copying** on and press **Import to NAS**.
4. Check the result and **Recent imports**. Originals stay on the card.

- **Folders that already exist.** A date that already has a shoot folder gets its name, so another card from the same day joins it. Files already in any of that date's folders are compared with the card and skipped when identical. A different photo with the same name is never replaced.
- **Through this computer.** With file checks on, a NAS import first reads the card into the offline folder, while other workers send the checked copies on to the NAS. Once every file is checked here, the card is done: it can be ejected, and Lightroom can open while the NAS catches up. If the upload stops, the complete laptop copy stays in Recent imports with **Send to NAS**. When the NAS has verified everything, the unchanged laptop copies are deleted. Without room on this computer, or with file checks off, the card goes straight to the NAS.
- **Stop and resume.** **Stop** keeps completed files and removes partial copies. **Resume import** carries on, also after the app restarts.
- **Eject.** **Eject the card when done** needs file checks on. **Eject** beside the card's name works at any time, and leaves a card alone if a different one is in the drive by then. On macOS it only asks you to eject the card yourself.
- Unselected shoots, excluded videos, clip thumbnails, `MEDIAPRO.XML`, LUTs and unrelated files are not imported.
- Only one import, delivery, backup or Send job runs at a time.

### Camera profiles

Use **Card intake** to import a card, **Recent imports** for previous jobs and their actions, and **Camera profiles** to inspect the latest local settings. Switching pages keeps a running import active. The profile page opens the most recently updated local copy, including after the card has been ejected or the NAS disconnected. Select another cache slot to view its current version.

Card Intake automatically backs up Sony saved camera settings (including custom names in `CAMSET`), Sony memory recall files (`CAMPROnn.DAT`) and Nikon menu settings (`NCSETxxx.BIN`). Expand **Camera profiles** on the inserted card, in the import result or in **Recent imports** to see the original card path, available fields and, after import, the copy locations.

On Windows, the latest file for each settings slot is under `%LOCALAPPDATA%\io.github.semmmer.cardintake\profile\current`. Profiles are grouped by model and by body serial when available. New contents are stored under `profile` beside `video` in the latest selected shoot. The shared index under `.card-intake/profile-index` lets another computer or a later shoot find the same backup. The app compares the actual bytes before skipping it. A changed file keeps its original name in a new version folder.

To restore the current settings, insert the card and open **Camera profiles**. If several cards are connected, choose the destination. **Write to inserted card** creates the recorded camera folders, copies the selected profile and reads the file back from the card to verify its xxHash64 checksum. An identical file is skipped. If the same name contains different settings, the page shows the file and asks whether to replace it.

Offline imports keep the version that was on the card with the shoot. **Send to NAS** checks that version even if the local `current` has changed. A card containing only settings uses the modification date of its most recent settings file for the destination.

**Camera profiles → Emulator** opens the α7R VI menu in Chinese or English. Choose Still, Movie or S&Q and use the category icons, arrow keys or menu search to find a setting. **Mapping gaps** lists menu items whose stored values still need identifying. On a supported CAMSET file the menu shows the values from the selected copy. You can edit mapped settings, individual Creative Look adjustments and still or movie MR names. Registered MR shooting values are available to inspect. [Sony α7R VI menu guide](https://helpguide.sony.net/ilc/2620/v1/en/contents/252h_list_of_menu_items_ilc2620.html)

Click a marking or drag the upper **Mode dial** to turn it. The arrow keys also step between positions. **1** and **2** recall MR1 and MR2 for the lower dial’s shooting mode. Turn to **✱** to select an exposure mode or MR1–MR10 from **Shoot Mode**. A recalled memory shows its own decoded settings. Dial movements only change the emulator preview. [Sony α7R VI dial guide](https://helpguide.sony.net/ilc/2620/v1/en/contents/202h_still_movie_sq_dial.html)

Open **Changes** to review the before and after values, including settings that change together. **Confirm & save copy** writes a separate DAT under the local `profile/edited` folder. Select a saved copy to review its changes or use it as the starting point for another edit. The camera import and its NAS backup retain their original contents.

To use an edited copy on the camera, select it in **Emulator → Changes**, choose the card and click **Review destination**. Double-click the confirmation button to write and verify the displayed file. Card Intake uses a free CAMSET slot, reserves the original filename, and recognizes a copy already on the card. Insert the card in camera slot 1 and choose **Setup → Reset/Save Settings → Save/Load Settings → Load** on the camera. [Sony Save/Load Settings guide](https://helpguide.sony.net/ilc/2620/v1/en/contents/0601_save_load_settings.html)

Sony CAMSET previews can include the model and save time. The α7R VI preview also reads the CAMSET header version, video system and named still memories MR1–MR10. The α1 II on firmware 4.00 can show shutter type, SteadyShot and metering mode. Legacy α7R IV and α9 II files can show the saved filename and photo filename prefix. Nikon Z 9 and Z f menu files report their embedded model and version. Recognized files are backed up in full even when their menu values are unavailable.

The profile page checks both SONY1 checksums and reads every framed record in the global and memory sections. The overview shows setting names and values. Expand a record to see its original bytes, or open **Technical details** within it for the record ID, file offset, element size, count and mapping source. Select a memory to see its saved settings. **Only records that differ across memories** compares the record values in this file, including missing entries. Expand a row to see which sections share each value. Other formats retain their known header fields and a paged byte view.

On the tested α7R VI (firmware 1.01, CAMSET header 1.00), global settings include exposure, autofocus, white balance, drive modes, image quality, movie formats and the still and movie memory titles. A **Linked record** changes with a tested menu setting. **Global settings** uses the measured combination of records to identify that setting. Intermediate values derived from a measured scale are marked **Inferred from scale**. Some stored choices persist while another option is active. The camera remembers continuous shooting speed in single-shot mode, and it can retain an HS HD proxy quality while the effective S HD quality is 6M.

The eight Creative Look adjustments are stored separately for each of the 12 named built-in looks. The overview shows the selected look. Expand an adjustment record to compare all 12. Picture Profile records also show the measured gamma and color-mode choices for PP1–6, PP10 and PP11. The movie format labels were checked against the frame rates and quality options returned by the body. [Sony α7R VI movie settings](https://helpguide.sony.net/ilc/2620/v1/en/contents/0412B_movie_setting.html)

**Inferred from profiles** identifies settings supported by same-model exports, including saved exposures, still MR1–10, movie MR1–5 and photo menu shortcuts. The section selector keeps the physical number for every memory. The α1 II firmware 4.00 reference contains 2,344 published field definitions. On the tested α7R VI layout, **Other-layout reference** shows a matching field from a structurally aligned region, including the originating α1 II record ID. A new raw value for a locally identified field can still show **Needs confirmation**. [Published α7R VI configuration and menu descriptions](https://www.amustard.com/underwater-settings-for-sony-a7r-vi/) · [Camset field definitions](https://github.com/camset-dev/camset/blob/ad547189fa0c8e0e15d105a003e64aa8878b145c/editor/definitions/ILCE-1M2_fw4.00.json)

**Matches global encoding** appears when at least two distinct values across a file's memories match complete sets of record IDs, shapes and bytes tested in ordinary still-photo A mode. Expand **Settings matching global encodings** under the selected memory to see each matching setting once. The global settings are collapsed while viewing a memory. A tested control whose menu label is unresolved shows its measured USB value. Numeric fields from the α1 II reference retain their raw signed value and element position when the α7R VI menu or unit is unverified.

Use **Compare with** to compare two imported exports. The section selector shows how many records changed in each section. If you recognize a setting and its value, expand the record and choose **Confirm mapping**. Confirmations are kept in the app’s local profile folder as `mapping.json`, scoped to the body model, CAMSET header version, layout, section, record and raw value.

### A camera that sends photos over FTP

Under **Camera FTP folder**, save the folder the camera uploads to (`\\NAS\FTP`). Its subfolders are searched too; `#recycle`, `@eaDir` and other hidden folders are left out. When an import to the NAS selects shoots the FTP folder has photos of, two options appear:

- **Skip photos already in FTP** (on by default) leaves on the card each photo the FTP folder has a file of with the same name and size. `EM_04408_1.JPG`, the FTP server's second `EM_04408.JPG`, counts as the same name.
- **Merge FTP photos into this import** (off each time, and only with Skip on) moves the FTP folder's photos from the same camera (by EXIF serial number) taken on the selected days into the shoots, sorted by capture date like the card's, under the camera's own names. Before relying on an FTP copy, it is hashed and compared with the card's: one that differs isn't the card's photo, so the card's is imported and the FTP file stays. Each photo is copied (between two shares of one server, the server copies it), its copy read back, and only then is the FTP file deleted, with any identical duplicates. A photo the shoot already has is just deleted from FTP; one that differs from the shoot's is left with a warning. Raws are rated as from the card, and folders left empty in the FTP folder are removed.

Copy to this computer ignores the FTP folder: a trip's laptop copy holds every photo on the card.

## Trips without the NAS

Under **Offline copies**, choose the offline folder (`Pictures\Card Intake Offline` by default). Tick **Copy to this computer**, which the app does itself when a card is read without a confirmed NAS, and press **Import to this computer**. Photos get the same folders, sidecars, checks and ratings as on the NAS.

- **Backup drives.** **Check / Init** tests a separate local volume and remembers it; photos go in its `.card-intake-<uuid>` folder. **Back up now** copies every offline shoot there, and **Also copy to backup drives** does it as part of an import. Nothing on a backup drive is replaced or removed.
- **Send to NAS** in Recent imports sends an offline shoot to the share with the usual checks, from the laptop copy or, when that's gone, from a backup drive.
- **Delete laptop copy** appears once Send has finished; click it twice. It deletes only files unchanged since the import. Backup drives and the NAS are never touched.

## Not mine

A borrowed card or camera can be marked **Not mine** instead of registered. The choice is remembered on this computer only. Its photos import normally, but a Not-mine camera's shutter readings are dropped. Undo it under **Not mine (n)** at the bottom of My Cards and My Cameras.

## Initial raw ratings

Every import gives proprietary raws (ARW, NEF, NRW, 3FR) a star rating in a same-stem `.xmp` beside the destination raw. Nothing on the card is changed. The rules run in this order:

1. **Locked in camera** (Protect): 5 stars and a Pick request.
2. **Camera rating** of 1–5.
3. **Computed**: 5, minus the ISO deduction below, minus one point for each full stop the exposure is slower than `1 / (focal length × crop factor)` seconds. Exposures of 1 second or longer lose nothing for the shutter.

| Recorded ISO | Deduction |
|---|---:|
| ≤800 | 0 |
| 801–3200 | 1 |
| 3201–6400 | 2 |
| 6401–12800 | 3 |
| 12801–25600 | 4 |
| ≥25601 | 5 |

An existing non-zero rating, including a reject, is kept, and so are develop settings and keywords. Card Intake adds keywords under **Card Intake** (`Computed rating`, `High ISO -2`, `Slow shutter -1` and so on) and its own properties in the namespace `https://github.com/semmmer/card_intake/ns/1.0/`. The plug-in turns a Pick request into a Pick flag when it adds a new photo. Camera and computed ratings need ExifTool; without it the import still succeeds, with a warning.

## Lightroom

1. In Lightroom Classic, create an **empty catalog**, set its catalog settings the way you want every shoot's, and close it.
2. In Card Intake, under **Lightroom → Catalog template, folders and Lightroom**, enter the template's path and save. To have your develop presets and profiles in every catalog, enter their folder under **Presets and profiles to install**.
3. Card Intake installs its plug-in in Lightroom's Modules folder (`%APPDATA%\Adobe\Lightroom\Modules\CardIntake.lrplugin`): restart Lightroom once. In **File → Plug-in Manager → Card Intake**, choose the develop presets for raws and for DxO DNGs, and the metadata preset.
4. After an import, use **Open in Lightroom** beside a shoot, or name a trip and use **Open as a trip**. Only shoots without a catalog can join a trip.

When a catalog Card Intake made opens, the plug-in adds every raw and DxO PureRAW DNG in its shoot folders that isn't in the catalog yet, in place, with the chosen presets, and builds Smart Previews. A photo you remove from the catalog stays out: `<catalog>.card-intake-added.txt` remembers every file the catalog has had (it travels with Finish and Reopen), and only files it has never had are added. To bring a removed photo back, use **Library → Synchronize Folder**. JPEG, HEIF and video stay out. A DNG named after its raw is stacked on it and takes its rating, flag and colour label. While Card Intake is uploading, arriving photos are added every few seconds. At any other time, use **Library → Plug-in Extras → Add new files from NAS**.

**Card Intake (start-up helper)** in the Export dialog exports nothing: it is what makes Lightroom start the plug-in at launch. The plug-in logs to `%LOCALAPPDATA%\Adobe\Lightroom\Logs\LrClassicLogs\CardIntake.log`.

## Deliver and Immich

Export JPEGs from Lightroom Classic into any folder inside the shoot, retouch them in PixCake if needed, then press **Deliver** in Recent imports. The preview shows new JPEGs and any PixCake versions ready to replace earlier Lightroom deliveries. Once you confirm, Deliver copies them with their current Lightroom stars into the shoot's folder among your finished photos, such as `\\NAS\Picture\MyPhoto\2026-11-06_夜景`. A trip's button covers every shoot in the trip.

- Lightroom and PixCake JPEGs are recognised from their metadata, and a PixCake version replaces its Lightroom twin. Camera JPEGs, unrecognised JPEGs and raws are never delivered.
- If you add the PixCake export after delivering the Lightroom JPEG, press **Deliver** again. The PixCake copy takes the same filename in the delivery folder. Both exports stay in the shoot folder. Later deliveries skip the finished PixCake copy.
- Copies are read back with xxHash64, and a new folder is moved in with one rename, so Immich never sees half of it.

Under **Deliver → Finished photos folder and Immich**, choose the folder Immich's external library watches. Optionally enter the Immich URL and an **admin API key** with `library.read` and `library.update` permissions, then choose the library to rescan after each delivery. The key is kept only in this computer's `settings.json`, and a failed rescan doesn't fail the delivery.

## Cards and cameras

**Card health.** CFexpress cards are NVMe drives with their own health log (life used, spare blocks, data written and read, power cycles, unsafe shutdowns, media errors, temperature) and serial number. How the app reads them depends on the reader:

| | Seen as an NVMe drive (USB4 or Thunderbolt reader) | Behind a JMicron JMS583 USB bridge | Behind another USB bridge |
|---|---|---|---|
| Windows | Read on insertion, without admin rights | Read by the app, which asks for admin rights each time | With [smartctl](https://www.smartmontools.org), with admin rights |
| macOS | With smartmontools installed | No | No |

A card the app can reach itself is known by its serial number, so formatting it in the camera keeps its record. Behind other USB bridges, and for SD cards in USB readers, only the volume ID is known, and a formatted card shows up as new (a Sony MRW-G3 on a plain USB port, rather than USB4, is such a bridge). The next time the app reads the card's serial number, on insertion or with **Read card health**, that record folds back into the card's own, with its imports. SD cards keep no health log. **Card details** shows what any card and its reader reveal without admin rights: the reader, its link speed, the SD size class and lock switch, and file system warnings.

For a formatted SD card, **Choose existing card…** on the new card or select a saved card under **Before importing**. **Possible match** shows evidence such as a shared camera model or the same capacity. If both records are already in **My Cards**, use **Merge…** on one and select the record to keep. Both import histories stay attached to that record, including their original dates and volume IDs.

**Shutter counts.** ExifTool reads the count of every photo on an inserted card, and the app keeps one count range per camera and shooting day. **Read NAS photos** reads every photo already on the share, so the graph goes back to the first shoot.

- Only **My Cameras** keep a history. A camera or card seen for the first time is a **New Camera** or **New Card** until you **Register** it. **Remove** (click twice) deletes a camera's history on every computer, or forgets a card on this one.
- Readings are checked against each other and the stored history: a count never goes down, and can't rise faster than the body shoots. Readings that don't fit are left out.
- The history is a SQLite database in the photo share, `.card-intake/shutter.sqlite`, shared by every computer running Card Intake; each keeps its own copy for when the share isn't connected. Update every computer together: an older build refuses a newer database.
- Photos outside the share can be counted where they are: `cargo run -p card_intake_core --example count_photos -- \\NAS\photos "\\NAS\old\Nikon Transfer"`.

**Camera notes.**

- **Sony**: `ShutterCount` is the mechanical count. ExifTool defines no electronic counter, so none is shown. The α7R VI's 500,000 is an unconfirmed life expectancy reference.
- **Nikon Z 9**: its shutter is electronic only, so the app charts `ShutterCount` as **Electronic shutter count** and shows no life percentage. Reading a real Z 9 card hasn't been tested.
- **Nikon Zf**: the mechanical count is charted against Nikon's 200,000 cycles, and the rest of `ShutterCount` is shown as **Electronic**.
- **Hasselblad X2D II 100C**: `.3FR` raws; ExifTool 13.59 finds no shutter count in them.
- **DJI Osmo Pocket 3**: no mechanical shutter. Its DNGs get no rating.

## Develop

Needs Rust (stable). On Windows: the MSVC toolchain, Visual Studio C++ Build Tools with a Windows SDK, and WebView2. On macOS: the Xcode command line tools.

```sh
cargo run -p card_intake_desktop                        # the app
cargo test --workspace                                  # Rust tests
npm ci --prefix tests/ui                                # once
npm test --prefix tests/ui                              # the page and the Lightroom plug-in (Node.js)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

Tests use temporary folders: they don't eject cards or write to configured shares.

**ExifTool** is needed for Deliver, shutter counts and computed ratings. The Windows installer carries its own copy, which the installed app uses before any on `PATH`. `scripts/install-windows.ps1` gets it on the first build with `scripts/fetch-exiftool.ps1`: ExifTool 13.59 into `apps/desktop/resources/exiftool`, after checking the archive's SHA-256. `cargo run` uses that copy too, and `CARD_INTAKE_EXIFTOOL` overrides both with a full path. On macOS and Linux, run `scripts/fetch-exiftool.sh` once.

**Installing on Windows.** Run `cargo install tauri-cli --version "^2" --locked` once. After each fix, `pwsh scripts/install-windows.ps1` builds the latest version and installs it for this user in `%LOCALAPPDATA%\Card Intake`. An open app closes immediately when idle and reopens after the update. If jobs are running, the script waits for the last one to finish. Workers hold `%LOCALAPPDATA%\io.github.semmmer.cardintake\busy.lock` while they run. The installer takes exclusive access before closing the app and holds it through installation. `-NoBuild` installs the installer built last. Starting the installed app again shows its existing window. `cargo run` builds start independently. On other systems, `cargo tauri build` inside `apps/desktop` makes the bundles; `--config bundle-exiftool.conf.json` adds the fetched ExifTool to them.

**Checks without a window.** Each prints JSON and exits; nothing is written to the card:

```sh
cargo run -p card_intake_desktop -- --report E:\              # what the app reads from a card
cargo run -p card_intake_desktop -- --health E:\              # the card's details and health log
cargo run -p card_intake_desktop -- --check-nas \\NAS\photos  # the NAS folder check
cargo run -p card_intake_desktop -- --shutter <folder>      # shutter counts of every photo in a folder
cargo run -p card_intake_desktop -- --deliver-plan <shoot> <finished photos> [catalog.lrcat]
cargo run -p card_intake_core --example card_storage -- E:\   # Windows: bus, reader, serial, health log
cargo run -p card_intake_core --example scan_card -- E:\
cargo run -p card_intake_core --example ftp_preview -- E:\ \\NAS\FTP  # what the camera's FTP folder has of a card
cargo run -p card_intake_core --example rate_card -- E:\ <temp folder> <exiftool>       # a rated import, into system temp only
cargo run -p card_intake_core --example deliver_temp -- <shoot> <finished photos> <exiftool>  # a real delivery, in system temp only
```

**Profile mapping checks.** Both only read the exported `CAMSET` files they are given. `python scripts/align-sony-profiles.py <α1 II export> <α7R VI export>` reproduces the reference ranges in `crates/core/src/profiles/mapping/sony_reference.rs` from the two published exports, which it checks by SHA-256; with `--memory-signatures <file>` it also writes the data kept in `ilce-7rm6-memory.json`. `python scripts/audit-sony-corpus.py <baseline.DAT> <files or folders> --output census.json` counts how many distinct values each record takes across α7R VI exports, without keeping the values.

**The page.** The app's page loads nothing from the network. Its fonts are in `ui/fonts`, and the content security policy in `apps/desktop/tauri.conf.json` allows only the app's own files, inline styles, `data:` thumbnails and its own commands.

**The demo.** `prototype/card-intake.html` is the app's page with a demo backend, so it opens in any browser with sample data. It takes its fonts from `ui/fonts` beside it. After changing anything in `ui` or `prototype/demo-backend.js`, run `node prototype/build-demo.cjs`; a test fails when the demo is out of date.

**Where things are kept.** `settings.json`, `ledger.json` (registered cards, their health readings and the last 100 imports) and this computer's `shutter.sqlite` are in `%APPDATA%\io.github.semmmer.cardintake\` (`~/Library/Application Support/io.github.semmmer.cardintake/` on macOS). `CARD_INTAKE_NAS`, `CARD_INTAKE_EXIFTOOL` and `CARD_INTAKE_SMARTCTL` override the NAS path and the tools' locations.

**The log.** The installed app has no console, so what it couldn't read, a start that failed and any panic go to `%LOCALAPPDATA%\io.github.semmmer.cardintake\logs\Card Intake.log` (`~/Library/Logs/io.github.semmmer.cardintake/` on macOS). A log over 1 MB starts again, and the one before it is kept as `Card Intake.old.log`. When the app can't start, because `settings.json` or `ledger.json` can't be read for instance, a message box says why, and the file is left as it is.

| Path | What |
|---|---|
| `crates/core` | Card detection, scanning, importing, ratings, shutter history, delivery |
| `apps/desktop` | The desktop app for Windows and macOS (Tauri 2) |
| `ui` | The app's page |
| `lrplugin/CardIntake.lrplugin` | The Lightroom Classic plug-in |
| `prototype` | The demo, built from the app's page |
| `tests/ui` | Tests of the page and the plug-in |
| `scripts` | The Windows installer script, the ExifTool download, and the Sony profile mapping checks |
