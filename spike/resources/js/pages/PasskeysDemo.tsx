// PROTOTYPE: register a passkey when signed in; sign in with autofill or the button when signed out.
import { usePasskeyRegister, usePasskeyVerify } from "@laravel/passkeys/react";

export default function PasskeysDemo({ email }: { email: string | null }) {
  const register = usePasskeyRegister({ onSuccess: () => { document.body.dataset.registered = "yes"; } });
  const verify = usePasskeyVerify({
    autofill: email === null,
    onSuccess: (r) => { window.location.href = r.redirect ?? "/passkeys-demo"; },
  });
  return (
    <main className="p-8">
      <p id="who">{email ?? "guest"}</p>
      {email ? (
        <button id="register" onClick={() => register.register("Spike")}>Add a passkey</button>
      ) : (
        <>
          <input id="username" type="text" autoComplete="username webauthn" />
          <button id="verify" onClick={() => verify.verify()}>Sign in with a passkey</button>
        </>
      )}
      <p id="error">{String(register.error ?? verify.error ?? "")}</p>
    </main>
  );
}
