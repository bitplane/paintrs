# Paintrs for Android

The same editor as the desktop app, laid out for fingers: the touch layout in `src/ui.rs`, run by
`android.app.NativeActivity` through winit. `PaintrsActivity` only hides the system bars, tells
the native side where the display cutout and keyboard are, and passes on the back button, the
photo picker and pictures to share.

- `native/` - the library the activity loads; it just calls `paintrs::run_android`.
- `app/` - the Gradle project. Building it builds `native/` with cargo-ndk first.
- `tools/palette.svg` - the icon: the artist palette from [Noto Emoji](https://github.com/googlefonts/noto-emoji),
  copyright 2013 Google LLC, under the Apache License 2.0.
- `tools/icon.py` - turns `palette.svg` into the adaptive launcher icon's vector drawables.
- `tools/play-graphics.py` - draws the Play Store icon and feature graphic from the same file.
- `tools/remote-build.sh` - runs the Gradle build on another machine.

The version is the one in the root `Cargo.toml`: `versionName` is it as is, and `versionCode` is
`major * 10000 + minor * 100 + patch`, so minor and patch stay under 100.

On a phone: pinch zooms, two fingers pan, and a long press on a colour picks the background
colour. Back closes the open menu, dialog or unfinished shape; with nothing open it puts the app in
the background rather than closing the picture. Pictures are saved to `Pictures/Paintrs`, where
the gallery finds them, and PDFs to `Documents/Paintrs`. Open and Paste From use Android's photo
picker instead of the file dialog, which needs no storage permission; a photo's EXIF orientation
is applied as it opens. File > Share hands the picture to another app as a PNG, through
`ShareProvider`. Dialogs are laid out for fingers too (`src/ui/sheet.rs`),
and the keyboard only comes up when a field is tapped, with the dialog moved above it. Printing
and the wallpaper commands aren't offered (Share offers printing), and the clipboard stays inside
the app.

## Building

Needs JDK 21, the Android SDK, the NDK, cargo-ndk, and the Android targets for the pinned
toolchain (`scripts/android-setup.sh` does the last three on CI):

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
export ANDROID_HOME=... ANDROID_NDK_HOME=...
cd android && ./gradlew assembleDebug             # -Pabis=x86_64 for just the emulator
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Or `BUILD_HOST=user@host just apk`, which builds on another machine with `tools/remote-build.sh`
and copies the APKs back.

## Releasing

`just release` as usual. The tag's run of `.github/workflows/release-check.yml` builds an APK and
an App Bundle signed with the release key, adds the APK to the GitHub Release beside the desktop
builds, and uploads the bundle to Play's production track. Without the signing key the release
goes ahead with no Android app; without the Play key the upload is skipped. Both are warnings on
the run.

### One-off setup

1. **The key.** One release key, kept outside the repo. Every update must be signed with it, so
   back it up.

   ```sh
   keytool -genkeypair -v -keystore ~/Documents/paintrs-release.jks -alias paintrs \
       -keyalg RSA -keysize 4096 -validity 10000
   ```

2. **GitHub.** The `release` environment holds the secrets. keytool makes a PKCS12 keystore,
   which has one password for both the store and the key.

   ```sh
   gh secret set --env release SIGNING_KEYSTORE_BASE64 < <(base64 -w0 ~/Documents/paintrs-release.jks)
   gh secret set --env release SIGNING_KEYSTORE_PASSWORD
   gh secret set --env release SIGNING_KEY_PASSWORD
   gh secret set --env release SIGNING_KEY_ALIAS --body paintrs
   ```

3. **Play App Signing.** When creating the app in the Play Console, upload this key with the PEPK
   tool the Console offers, so Play and GitHub installs are signed alike and can update each other.
   Google won't change the key afterwards.
4. **The first release as a draft.** Play's API only makes drafts until the app has been
   published, so before the first tag set

   ```sh
   gh variable set PLAY_TRACK --body internal
   gh variable set PLAY_RELEASE_STATUS --body draft
   ```

   then finish the draft in the Console. Once the app is live, delete both variables and releases
   go straight to production. New personal developer accounts must run a closed test before
   production; set `PLAY_TRACK` to `alpha` (Play's closed testing track) for that.
5. **Service account.** In Users and permissions, give the account access to this app with
   "Release to production, exclude devices, and use Play App Signing", then
   `gh secret set --env release PLAY_SERVICE_ACCOUNT_JSON < key.json` and delete the file.
6. **Play policy forms.** App content: privacy policy, data safety, target audience, content rating.
