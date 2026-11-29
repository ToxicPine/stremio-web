# Google TV integration

Google TV controls the For You screen. An app can give Google a way to play a title, suggest what to watch, or help viewers pick up where they left off. Each uses a different interface.

## Interfaces and what viewers get

| Interface | What it does for viewers |
| --- | --- |
| Android TV launcher and App Links | Viewers can find the app in **Your apps** and open a specific movie or episode from a link. [TV app setup](https://developer.android.com/training/tv/get-started/create) · [App Links](https://docs.expo.dev/linking/android-app-links/) |
| Media Actions catalog feed | Adds our service as a way to watch a matched title. Google matches the feed record using its metadata, including the IMDb ID where available, and opens the playback URL we supplied. That URL can carry our Stremio ID. Google onboards providers. [Media Actions](https://developers.google.com/actions/media) · [WatchAction example](https://developers.google.com/actions/media/reference#watch-actions-example) |
| Engage Continue Watching | Viewers can resume an unfinished title or open the next episode from Home. New integrations use Engage and require enrollment. [Continue Watching](https://developer.android.com/guide/playcore/engage/tv/continue-watching) · [Engage enrollment](https://developer.android.com/guide/playcore/engage/tv/getting-started) |
| Engage recommendations and entitlements | Eligible partners can suggest titles and share subscription access so Google can recommend things viewers can watch. Partners can also submit non-personalized recommendations from a backend. Google chooses where suggestions appear. Entitlements require a Media Actions feed. [Recommendations](https://developer.android.com/guide/playcore/engage/tv/recommendations) · [Partner REST API](https://developer.android.com/guide/playcore/engage/tv/recommendations/rest) · [Entitlements](https://developer.android.com/guide/playcore/engage/tv/entitlements) |
| Android TV Preview Channels and search | Compatible launchers can show an app-owned row, and Android TV system search can surface results from an app. Test both on the target launcher. [Preview Channels](https://developer.android.com/training/tv/discovery/recommendations-channel) · [TV search](https://developer.android.com/training/tv/discovery/searchable) |

## Suggested plan

1. **Build a TV APK.** Use Expo SDK 58 with its documented `react-native-tvos` version and the TV config plugin. Check that the build works with the existing Android core and that the app launches from **Your apps** on the target box. [Expo TV setup](https://docs.expo.dev/guides/building-for-tv/) · [SDK compatibility](https://docs.expo.dev/versions/v58.0.0/#each-expo-sdk-version-depends-on-a-react-native-version)
2. **Prove deep-link playback with zero new Kotlin.** Use `expo-video` (`~58.0.14` for SDK 58) and Expo Router. Resolve a known Cinemeta movie and episode through the existing core. Test verified HTTPS links on cold and warm starts, remote focus and playback controls, and resume after relaunch. Check representative streams and add-on subtitles early. [Expo Video](https://docs.expo.dev/versions/v58.0.0/sdk/video/) · [Mobile app config](../apps/mobile/app.config.ts)
3. **Check Media Actions eligibility in parallel.** Once playback works, submit a small feed of titles we can reliably offer, with stable IDs, regional availability, and the tested links. Verify that a matched Google TV card opens the correct title through our offer. [Feed onboarding](https://developers.google.com/actions/media)
4. **Add Continue Watching if Engage access is available.** Use a small Android-only Expo module to publish progress and resume links. Verify on-device with Google’s verification app, then add personalized recommendations or entitlements if needed. [Engage verification](https://developer.android.com/guide/playcore/engage/tv/getting-started#testing)
