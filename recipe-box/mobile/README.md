# Family Recipes

One Expo (React Native) codebase for the Family Recipes iPhone and Android apps. The app talks only to the family recipe server. Google and other AI readers stay on that server; the phone never receives AI keys.

Store listing comes later, after the family has used the apps.

## What you need

- Node.js 24 and npm
- For iPhone: a Mac with Xcode, or Expo Go for everything except the share sheet
- For Android: Android Studio and an emulator or device (`adb`). This Mac currently has Xcode, and `adb` is not installed.

Flutter is not used.

## Install

```bash
cd recipe-box/mobile
npm install
```

## Run on iPhone

Everyday screens (server address, sign in, recipes, cook mode, camera, photos) can run in Expo Go:

```bash
cd recipe-box/mobile
npx expo start
```

Then open the project in Expo Go on the iPhone, or press `i` to try the iOS Simulator.

The share sheet needs a development build, because iOS share extensions are native code that Expo Go cannot load:

```bash
cd recipe-box/mobile
npx expo prebuild
npx expo run:ios
```

That creates the `ios` folder, adds the Family Recipes share extension, and installs a development build. After that, `npx expo start --dev-client` talks to that build.

On a physical iPhone, trust the developer certificate in Settings if iOS asks.

## Run on Android

Expo Go can run the same everyday screens:

```bash
cd recipe-box/mobile
npx expo start
```

Press `a` if an emulator is running, or scan the QR code with Expo Go.

Share-sheet receiving needs a development build:

```bash
cd recipe-box/mobile
npx expo prebuild
npx expo run:android
```

`adb` and the Android SDK must be installed for that command.

## First launch

1. Enter the family server address, such as `https://recipes.example.com`.
2. Or paste an invite link, open an invite deep link, or scan the invite QR code. The app fills in the server address from that link.
3. Sign in with a family username and password. If the recipe box has no accounts yet, the app offers the first admin account. If you used an invite, you can create your login.
4. A saved login opens the recipe list when `GET /api/me` still works.

Deep links use the `familyrecipes` scheme, for example:

```text
familyrecipes://invite/INVITE_TOKEN?server=https://recipes.example.com
```

A normal invite URL from the server looks like `https://recipes.example.com/invite/INVITE_TOKEN`. Paste that URL if the phone does not open it as a link.

## Share sheet

The app is set up to appear in the iPhone and Android share sheets for a link, text, or photo, then open the add/import flow.

That requires `expo-share-intent` native config, which is already in `app.json`. Expo Go cannot receive shares. Build a development client as shown above, then share a recipe link or photo from Safari, Chrome, Photos, or another app and choose Family Recipes.

Until that device build exists, paste the link or photo inside Add a recipe.

## Cook mode

Cook mode shows one step at a time in large type, with Previous and Next. **Keep screen on** starts Off. The phone uses `expo-keep-awake` only while that control is On and cook mode is open. Leaving cook mode, or turning the control Off, lets the screen sleep again.

If a step names a time, such as `45 min` or `10-15 mins`, cook mode offers a timer for that step. The timer shows the time left and what it is for. On a development build, the iPhone also shows that timer as a Live Activity on the Lock Screen and Dynamic Island, and Android shows an ongoing notification. Expo Go can run the in-app timer, but not the Live Activity.

## Typecheck

```bash
cd recipe-box/mobile
npm run typecheck
```
