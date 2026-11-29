//! Android's system trust verifier needs the JVM and application class loader.
//! Keep this one platform initialization call out of the shared UniFFI contract.
use jni::{EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_mangle, objects::JObject};

#[jni_mangle("org.stremio.streaming.StreamingTls")]
pub fn initialize<'caller>(
    mut env: EnvUnowned<'caller>,
    _object: JObject<'caller>,
    context: JObject<'caller>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<ThrowRuntimeExAndDefault>();
}
