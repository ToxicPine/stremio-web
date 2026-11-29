import { afterAll, expect, test } from 'bun:test'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { build } from 'vite'
import { streamingBuild } from '../../platform/web/vite'

const temporary = await mkdtemp(join(tmpdir(), 'stremio-streaming-build-'))
afterAll(() => rm(temporary, { recursive: true, force: true }))
test('invalid build modes fail instead of silently selecting a package', () => {
  expect(() => streamingBuild('typo')).toThrow('STREMIO_STREAMING_MODE')
})
for (const mode of ['bundled', 'external'])
  for (const ssr of [false, true]) {
    test(`${mode} ${ssr ? 'SSR' : 'client'} builds replace the capability`, async () => {
      const directory = join(temporary, `${mode}-${ssr}`)
      const entry = join(temporary, 'entry.js')
      await Bun.write(
        entry,
        'export function configuration() { return __BUNDLED_STREAMING_SERVER__ ? "managed" : "service-settings" }',
      )
      await build({
        configFile: false,
        root: temporary,
        logLevel: 'silent',
        plugins: [streamingBuild(mode)],
        build: {
          outDir: directory,
          emptyOutDir: true,
          minify: true,
          rolldownOptions: { output: { entryFileNames: 'entry.js' } },
          ssr: ssr ? entry : undefined,
          lib: { entry, formats: ['es'], fileName: () => 'entry.js' },
        },
      })
      const output = await Bun.file(join(directory, 'entry.js')).text()
      expect(output).not.toContain('__BUNDLED_STREAMING_SERVER__')
      expect(output).toContain(
        mode === 'bundled' ? 'managed' : 'service-settings',
      )
      expect(output).not.toContain(
        mode === 'bundled' ? 'service-settings' : 'managed',
      )
      expect(
        await Bun.file(join(directory, 'streaming-build.json')).exists(),
      ).toBe(false)
    })
  }
