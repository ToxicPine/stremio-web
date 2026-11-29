import { Host, Text } from '@expo/ui'
import { YStack } from 'tamagui'

export default function HomeScreen() {
  return (
    <YStack flex={1} bg="background" justify="center" items="center" p="6">
      <Host matchContents>
        <Text>Stremio</Text>
      </Host>
    </YStack>
  )
}
