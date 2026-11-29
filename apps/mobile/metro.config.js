const { getDefaultConfig } = require('expo/metro-config')
const { withTamagui } = require('@tamagui/metro-plugin')
const { loadTamagui } = require('@tamagui/static')

const tamagui = {
  components: ['tamagui'],
  config: './tamagui.config.ts',
  outputCSS: './tamagui.generated.css',
}

module.exports = (async () => {
  await loadTamagui(tamagui)
  // Tamagui's Babel compiler excludes Expo's Rust transformer. Keep its
  // config/CSS integration and runtime styling, with Expo handling transforms.
  const config = withTamagui(getDefaultConfig(__dirname), {
    ...tamagui,
    disable: true,
  })
  return config
})()
