declare const __BUNDLED_STREAMING_SERVER__: boolean

// Vite replaces this for client and SSR. Plain Bun consumers default to the
// external variant; launchers select ownership through explicit entry points.
export const bundledStreaming =
  typeof __BUNDLED_STREAMING_SERVER__ !== 'undefined' &&
  __BUNDLED_STREAMING_SERVER__
