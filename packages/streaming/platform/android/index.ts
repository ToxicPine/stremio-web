import { requireNativeModule } from 'expo'

interface StreamingModule {
  start(): Promise<string>
  stop(): Promise<void>
  probe(path: string): Promise<string>
  remux(input: string, output: string): Promise<void>
}

// JSON media descriptions are serialized in Rust; binary media stays native.
export const streaming =
  requireNativeModule<StreamingModule>('StremioStreaming')
