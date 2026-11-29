import '../../tamagui.generated.css'

import {
  DarkTheme,
  DefaultTheme,
  ThemeProvider,
} from 'expo-router/react-navigation'
import { Stack } from 'expo-router/stack'
import { StatusBar } from 'expo-status-bar'
import { useColorScheme } from 'react-native'
import { TamaguiProvider } from 'tamagui'
import { tamaguiConfig } from '../../tamagui.config'

export default function RootLayout() {
  const scheme = useColorScheme() ?? 'light'
  return (
    <TamaguiProvider config={tamaguiConfig} defaultTheme={scheme}>
      <ThemeProvider value={scheme === 'dark' ? DarkTheme : DefaultTheme}>
        <StatusBar />
        <Stack screenOptions={{ headerShown: false, title: 'Stremio' }} />
      </ThemeProvider>
    </TamaguiProvider>
  )
}
