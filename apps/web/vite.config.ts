import { realpathSync } from 'node:fs'

import { defineConfig, searchForWorkspaceRoot } from 'vite'

import { tanstackStart } from '@tanstack/react-start/plugin/vite'

import viteReact from '@vitejs/plugin-react'
import { streamingBuild } from '../../packages/streaming/platform/web/vite.ts'

const config = defineConfig({
  resolve: { tsconfigPaths: true },
  server: {
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        realpathSync(
          new URL('../../packages/core/result-core', import.meta.url),
        ),
      ],
    },
  },
  plugins: [
    streamingBuild(process.env.STREMIO_STREAMING_MODE),
    tanstackStart(),
    viteReact(),
  ],
})

export default config
