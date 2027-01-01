(() => {
  const seen = e => { const r = e.getBoundingClientRect(); const st = getComputedStyle(e); return r.width > 1 && r.height > 1 && st.visibility !== 'hidden' && st.display !== 'none'; };
  // The page, what its elements keep to themselves, and the frames of its own that show: a login stands in any of them.
  const roots = [], away = [];
  const enter = root => {
    roots.push(root);
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) enter(e.shadowRoot);
      if (e.tagName !== 'IFRAME' || !seen(e)) continue;
      let its = null;
      try { its = e.contentDocument; } catch (_) {}
      if (its) enter(its); else away.push(e);
    }
  };
  enter(document);
  const all = what => roots.flatMap(root => Array.from(root.querySelectorAll(what)));
  if (all('input[type=password]').some(seen)) return 'true';
  const says = (e, words, its = e.textContent) => words.test((its || '').trim() || (e.getAttribute('aria-label') || '').trim());
  // A way to log out anywhere in the page, a closed menu's too, is someone logged in, whatever else it offers.
  const out = /^(log\s*-?\s*out|sign\s*-?\s*out|cerrar sesión|se déconnecter|déconnexion|abmelden|ausloggen|disconnetti|esci|terminar sessão|sair|uitloggen|afmelden|wyloguj( się)?|выйти|ログアウト|サインアウト|로그아웃|退出登录|退出登錄|登出)$/i;
  if (all('a, button, [role=button], [role=menuitem]').some(e => says(e, out))) return 'false';
  const ask = /^(log\s*-?\s*in|sign\s*-?\s*in|iniciar sesión|se connecter|connexion|anmelden|einloggen|accedi|iniciar sessão|fazer login|inloggen|aanmelden|zaloguj( się)?|войти|ログイン|サインイン|로그인|登录|登錄|登入)$/i;
  if (all('a, button, [role=button]').some(e => says(e, ask, e.innerText) && seen(e))) return 'true';
  // Another site's frame cannot be looked into: one large enough to log in at says by its address that it is for that.
  const place = /\/(log-?in|sign-?in|sso|authorize)\/?$/i;
  const asks = f => { const r = f.getBoundingClientRect(); if (r.width < 200 || r.height < 150) return false; try { return place.test(new URL(f.src).pathname); } catch (_) { return false; } };
  return away.some(asks) ? 'true' : 'false';
})()
