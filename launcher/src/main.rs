//! camada-android's launcher, in Rust with GPUI.
mod campo; mod dados;
use campo::Campo;
use dados::{Ajustes, Captura, Conta, Jogo, Novidade};
use gpui::{canvas, div, img, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba, size, svg, transparent_black, AnyElement, App, AssetSource, Bounds, ClickEvent, Context, CursorStyle, Decorations, Div, Entity, FontWeight, HitboxBehavior, Hsla, MouseButton, ObjectFit, Pixels, Point, ResizeEdge, SharedString, Size, Stateful, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions};
use std::{borrow::Cow, path::PathBuf, time::Duration};

struct Arte;
macro_rules! arte { ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../arte/", $n, ".svg")))),*] } }
const ARTE: &[(&str, &[u8])] = arte!("logo", "seta", "menu", "fechar", "minimizar", "elo", "voltar", "busca", "pessoa", "certo", "mais", "jogar");
impl AssetSource for Arte {
    fn load(&self, p: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> { Ok(ARTE.iter().find(|a| p.strip_suffix(".svg") == Some(a.0)).map(|a| Cow::Borrowed(a.1))) }
    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> { Ok(ARTE.iter().map(|a| format!("{}.svg", a.0).into()).collect()) }
}

const FUNDO: u32 = 0x222226; const PAINEL: u32 = 0x2b2b30; const CARTAO: u32 = 0x36363c; const REALCE: u32 = 0x44444c; const FRACO: u32 = 0xa4a4ad; const AZUL: u32 = 0x5b5bea;
fn icone(n: &str, t: f32, cor: u32) -> gpui::Svg { svg().path(SharedString::from(format!("{n}.svg"))).size(px(t)).flex_none().text_color(rgb(cor)) }

#[derive(Clone, Copy, PartialEq)] enum Tela { Inicio, Ajustes }
#[derive(Clone, Copy, PartialEq)] enum Aba { Geral, Graficos, Contas, Capturas, Plugins, Ferramentas }
#[derive(Clone, Copy, PartialEq)] enum Sobre { Nada, Contas, Menu, Entrar }
struct Jogando { perfil: String }
/// (name, rest of the line, active)
type Plugin = (String, String, bool);

struct Launcher {
    tela: Tela, aba: Aba, sobre: Sobre, ajustes: Ajustes, contas: Vec<Conta>, atual: usize, avatar: Option<PathBuf>, roblox: Option<String>, jogos: Vec<Jogo>, tem_recentes: bool, carregando: bool,
    achados: Vec<Jogo>, buscando: bool, busca: Entity<Campo>, nova: Entity<Campo>, jogando: Vec<Jogando>, aviso: Option<SharedString>, serie: usize, gpus: Vec<(String, String)>, monitores: Vec<(String, String)>, /* microphone?, internal name, description */ sons: Vec<(bool, String, String)>, capturas: Vec<Captura>, pasta: Option<PathBuf>, plugins: Vec<Plugin>, atualizacao: Option<Novidade>, isolamento: Option<String>, sair: bool, ocupado: bool, fonte: SharedString,
}

const AJUDA_ISOLAMENTO: &str = "https://github.com/PLNastalli/camada-android#ubuntu-2404-and-the-sandbox";
const ABERTO: &str = "Roblox is already open in this account, in another window. Click Play again to close it and open a new one.";
impl Launcher {
    fn novo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let eu = cx.entity().downgrade(); let eu2 = eu.clone();
        let busca = cx.new(|cx| Campo::novo("Search for a game or paste a Roblox link", cx).ao_enter(move |t, _, cx| { let t = t.to_string(); let _ = eu.update(cx, |s, cx| s.procurar(t, cx)); }));
        let nova = cx.new(|cx| Campo::novo("account name (letters, numbers, - and _)", cx).ao_enter(move |t, _, cx| { let t = t.to_string(); let _ = eu2.update(cx, |s, cx| s.criar_conta(&t, cx)); }));
        let nomes = cx.text_system().all_font_names(); let fonte = ["Inter", "Adwaita Sans", "Cantarell", "Noto Sans", "Ubuntu", "DejaVu Sans"].into_iter().find(|f| nomes.iter().any(|n| n == f)).unwrap_or("sans-serif").into();
        let ajustes = Ajustes::ler(); let contas = dados::contas(); let ult = ajustes.valor("conta", "principal"); let atual = contas.iter().position(|c| c.perfil == ult).unwrap_or(0);
        let mut s = Launcher { tela: Tela::Inicio, aba: Aba::Geral, sobre: Sobre::Nada, ajustes, contas, atual, avatar: None, roblox: dados::roblox(), jogos: vec![], tem_recentes: false, carregando: false, achados: vec![], buscando: false, busca, nova, jogando: vec![], aviso: None, serie: 0, gpus: vec![], monitores: vec![], sons: vec![], capturas: vec![], pasta: None, plugins: vec![], atualizacao: None, isolamento: None, sair: false, ocupado: false, fonte };
        match std::env::var("CAMADA_LAUNCHER_TELA").as_deref() { Ok("graficos") => { s.tela = Tela::Ajustes; s.aba = Aba::Graficos } Ok("geral") => s.tela = Tela::Ajustes, Ok("contas") => { s.tela = Tela::Ajustes; s.aba = Aba::Contas } Ok("ferramentas") => { s.tela = Tela::Ajustes; s.aba = Aba::Ferramentas } Ok("capturas") => { s.tela = Tela::Ajustes; s.aba = Aba::Capturas; s.ver_capturas(cx) } Ok("plugins") => { s.tela = Tela::Ajustes; s.aba = Aba::Plugins } _ => {} }
        s.carregar(cx); s.sondar(cx); s.fundo(cx, dados::limpar, |_, _, _| {}); s.novidades(cx);
        cx.observe_window_activation(window, |s, w, cx| if w.is_window_active() { s.reler(cx) }).detach(); s
    }
    /// Runs `f` off the interface and gives the result to `g`.
    fn fundo<T: Send + 'static>(&self, cx: &mut Context<Self>, f: impl FnOnce() -> T + Send + 'static, g: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static) {
        let t = cx.background_executor().spawn(async move { f() });
        cx.spawn(async move |eu, cx| { let r = t.await; let _ = eu.update(cx, |s, cx| { g(s, r, cx); cx.notify() }); }).detach();
    }
    fn conta(&self) -> &Conta { &self.contas[self.atual] }
    fn avisar(&mut self, t: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.aviso = Some(t.into()); self.serie += 1; let n = self.serie; cx.notify();
        cx.spawn(async move |eu, cx| { cx.background_executor().timer(Duration::from_secs(6)).await; let _ = eu.update(cx, |s, cx| if s.serie == n { s.aviso = None; cx.notify() }); }).detach();
    }
    fn carregar(&mut self, cx: &mut Context<Self>) {
        let c = self.conta().clone(); self.avatar = None; self.carregando = true; let (p, id) = (c.perfil.clone(), c.id);
        self.fundo(cx, move || dados::avatar(id), { let p = p.clone(); move |s, a, _| if s.conta().perfil == p { s.avatar = a } });
        let mut v = dados::recentes(&std::fs::read_to_string(c.pasta().join("recentes")).unwrap_or_default()); v.truncate(12); let tem = !v.is_empty();
        self.fundo(cx, move || if tem { dados::completar(v) } else { dados::populares() }, move |s, j, _| if s.conta().perfil == p { s.jogos = j; s.tem_recentes = tem; s.carregando = false });
    }
    fn sondar(&mut self, cx: &mut Context<Self>) {
        let par = |t: String| t.lines().filter_map(|l| l.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string()))).collect::<Vec<_>>();
        self.fundo(cx, move || (par(dados::pedir(&["--gpus"]).unwrap_or_default()), par(dados::pedir(&["--monitores"]).unwrap_or_default())), |s, (g, m), _| { s.gpus = g; s.monitores = m }); self.ler_plugins(cx); self.ler_sons(cx);
        self.fundo(cx, || dados::pedir(&["--isolamento"]).err(), |s, r, _| s.isolamento = r);
    }
    fn ler_sons(&mut self, cx: &mut Context<Self>) { self.fundo(cx, || dados::sons(&dados::pedir(&["--sons"]).unwrap_or_default()), |s, v, _| s.sons = v) }
    /// The system default, the connected devices and, if that is the case, the chosen one that isn't connected now.
    fn aparelhos(&self, k: &str, mic: bool) -> Vec<(String, String)> { let mut v = vec![("auto".to_string(), "System default".to_string())]; v.extend(self.sons.iter().filter(|s| s.0 == mic).map(|s| (s.1.clone(), s.2.clone()))); let a = self.ajustes.valor(k, "auto"); if !v.iter().any(|x| x.0 == a) { v.push((a, "Your choice (not connected now)".into())) } v }
    /// Lists the captures and then adds the thumbnails, one by one.
    fn ver_capturas(&mut self, cx: &mut Context<Self>) { self.fundo(cx, || dados::pedir(&["--pasta-de-capturas"]).ok().map(|p| { let p = PathBuf::from(p); (dados::capturas(&p), p) }), |s, r, cx| { let Some((v, p)) = r else { return }; s.pasta = Some(p); let velhas = std::mem::take(&mut s.capturas); s.capturas = v.into_iter().map(|mut c| { c.mini = velhas.iter().find(|x| x.arq == c.arq).and_then(|x| x.mini.clone()); c }).collect(); s.miniaturas(cx) }) }
    fn miniaturas(&mut self, cx: &mut Context<Self>) { let faltam: Vec<Captura> = self.capturas.iter().filter(|c| c.mini.is_none()).cloned().collect(); if faltam.is_empty() { return } let e = cx.background_executor().clone();
        cx.spawn(async move |eu, cx| { for c in faltam { let arq = c.arq.clone(); let Some(m) = e.spawn(async move { dados::miniatura(&c) }).await else { continue }; if eu.update(cx, |s, cx| { if let Some(x) = s.capturas.iter_mut().find(|x| x.arq == arq) { x.mini = Some(m) } cx.notify() }).is_err() { break } } }).detach(); }
    fn captura(&self, i: usize, c: &Captura, cx: &mut Context<Self>) -> AnyElement { let (a, b, d) = (c.arq.clone(), c.arq.clone(), c.arq.clone());
        div().id(SharedString::from(format!("cap{i}"))).flex_none().w(px(216.)).flex().flex_col().gap_1().p_2().rounded(px(14.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_with_system(&a)))
            // dragging out of the launcher hands over the file: that is how it is shared with Discord, the browser or a folder
            .on_drag(d, |_, _, _, cx| cx.new(|_| gpui::Empty)).external_drag_payload(|p: &PathBuf, _, _| Some(gpui::ExternalDragPayload::Files(gpui::FileDragPaths::new([(p.clone(), false)]))))
            .child(div().relative().w(px(200.)).h(px(112.)).rounded(px(10.)).overflow_hidden().bg(rgb(CARTAO)).when_some(c.mini.clone(), |d, p| d.child(img(p).size_full().object_fit(ObjectFit::Cover).rounded(px(10.))))
                .when(c.video, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(div().size(px(38.)).rounded_full().bg(rgba(0x000000a8)).flex().items_center().justify_center().child(icone("jogar", 18., 0xffffff))))))
            .child(div().flex().items_center().child(div().flex_1().text_size(px(13.)).child(c.quando.clone())).child(div().id(SharedString::from(format!("onde{i}"))).px_2().py(px(2.)).rounded_full().text_size(px(12.)).text_color(rgb(FRACO)).hover(|d| d.bg(rgb(REALCE))).child("Folder").on_click(cx.listener(move |_, _: &ClickEvent, _, cx| { cx.stop_propagation(); cx.reveal_path(&b) })))).into_any_element() }
    fn ler_plugins(&mut self, cx: &mut Context<Self>) { self.fundo(cx, || dados::pedir(&["--plugins"]).unwrap_or_default(), |s, t, _| s.plugins = t.lines().filter_map(|l| { let (n, r) = l.split_once(": ")?; let (e, p) = r.split_once("; ")?; Some((n.into(), p.into(), matches!(e, "active" | "ativo"))) }).collect()); }
    /// When coming back to the window or closing the game: the account may have signed in, the list of games changed, and the downloaded version may be able to go in.
    fn reler(&mut self, cx: &mut Context<Self>) { let v = dados::contas(); self.roblox = dados::roblox(); if matches!(self.atualizacao, Some(Novidade::Espera(_))) { self.novidades(cx) } if self.tela == Tela::Ajustes { self.ajustes = Ajustes::ler(); self.ler_sons(cx); if self.aba == Aba::Capturas { self.ver_capturas(cx) } } if let Some(t) = dados::voltou() { self.avisar(t, cx) } if v != self.contas { let p = self.conta().perfil.clone(); self.contas = v; self.atual = self.contas.iter().position(|c| c.perfil == p).unwrap_or(0); self.carregar(cx) } cx.notify() }
    fn escolher(&mut self, i: usize, cx: &mut Context<Self>) { self.atual = i; self.sair = false; self.sobre = Sobre::Nada; let p = self.conta().perfil.clone(); self.mudar("conta", &p, cx); self.jogos.clear(); self.carregar(cx) }
    fn mudar(&mut self, k: &str, v: &str, cx: &mut Context<Self>) {
        // another window may have changed the file (an import): starts from what is saved
        self.ajustes = Ajustes::ler(); self.ajustes.0.insert(k.into(), v.into()); if let Err(e) = self.ajustes.gravar() { self.avisar(format!("Couldn't save the settings: {e}"), cx) } cx.notify();
        // the sound changes right away, even with the game open
        if let Some(q) = match k { "saida_som" => Some("saida"), "entrada_som" => Some("microfone"), "microfone" => Some("ouvir"), _ => None } { let (c, t) = (self.contas.clone(), format!("som\t{q}\t{v}")); self.fundo(cx, move || dados::avisar_abertos(&c, &t), |_, _, _| {}) }
    }
    fn criar_conta(&mut self, n: &str, cx: &mut Context<Self>) {
        let n = n.trim(); if !dados::nome_ok(n) { return self.avisar("Use only unaccented letters, numbers, - and _ (up to 32).", cx) } if self.contas.iter().any(|c| c.perfil == n) { return self.avisar("There is already an account with that name.", cx) }
        if let Err(e) = std::fs::create_dir_all(dados::base().join("perfis").join(n)) { return self.avisar(format!("Couldn't create the account: {e}"), cx) }
        self.nova.update(cx, |c, cx| c.limpar(cx)); self.contas = dados::contas(); if let Some(i) = self.contas.iter().position(|c| c.perfil == n) { self.escolher(i, cx) } self.avisar("Account created. Click Play to log in to it.", cx);
    }
    fn jogar(&mut self, link: Option<String>, cx: &mut Context<Self>) {
        let p = self.conta().perfil.clone(); self.sobre = Sobre::Nada; let pasta = self.conta().pasta();
        // already open (even from another launcher): says so; clicking again while the message shows closes that one and opens another
        let mut ja = dados::aberto(&pasta, "");
        // still opening: a second click doesn't open another game; a link waits and goes to the window that is opening
        if !ja && self.jogando.iter().any(|j| j.perfil == p) { if link.is_none() { return self.avisar("Roblox is opening.", cx) } ja = true }
        if ja && link.is_none() { if self.aviso.as_ref().is_none_or(|a| a != ABERTO) { return self.avisar(ABERTO, cx) }
            self.avisar("Closing the Roblox that was open...", cx); return self.fundo(cx, move || dados::fechar(&pasta), |s, ok, cx| if ok { s.aviso = None; s.jogar(None, cx) } else { s.avisar("It didn't answer. Close the Roblox window from the taskbar.", cx) }) }
        match dados::jogar(&p, link.as_deref()) {
            Err(e) => self.avisar(e, cx),
            // with the game open, the new process only hands over the link and ends
            Ok(mut f) => { if !ja { self.jogando.push(Jogando { perfil: p.clone() }) } else { self.avisar("Link sent to the open Roblox.", cx) }
                self.fundo(cx, move || f.wait().is_ok_and(|s| s.success()), move |s, bem, cx| { if ja { return } s.jogando.retain(|j| j.perfil != p); s.reler(cx); s.carregar(cx); if !bem { let m = dados::motivo(); s.avisar(m, cx) } }) }
        } cx.notify()
    }
    fn procurar(&mut self, t: String, cx: &mut Context<Self>) {
        if t.trim().is_empty() { return } if let Some(l) = dados::link(&t) { self.busca.update(cx, |c, cx| c.limpar(cx)); return self.jogar(Some(l), cx) }
        self.buscando = true; self.achados.clear(); cx.notify(); self.fundo(cx, move || dados::buscar(&t), |s, v, cx| { s.buscando = false; if v.is_empty() { s.avisar("No games found.", cx) } s.achados = v });
    }
    fn tarefa(&mut self, args: &'static [&'static str], cx: &mut Context<Self>) { if self.ocupado { return } self.ocupado = true; cx.notify(); self.fundo(cx, move || dados::pedir(args), |s, r, cx| { s.ocupado = false; s.ajustes = Ajustes::ler(); s.roblox = dados::roblox(); let t = match r { Ok(t) => t.lines().last().unwrap_or("Done.").to_string(), Err(e) => e }; s.avisar(t, cx) }) }
    /// The first click asks; the second deletes the current account's saved session.
    fn sair_da_conta(&mut self, cx: &mut Context<Self>) { if !self.sair { self.sair = true; return cx.notify() } self.sair = false; let p = self.conta().perfil.clone();
        self.fundo(cx, move || { let q = format!("--perfil={p}"); if p == "principal" { dados::pedir(&["--esquecer-sessao"]) } else { dados::pedir(&["--esquecer-sessao", &q]) } }, |s, r, cx| { s.avisar(r.unwrap_or_else(|e| e), cx); s.reler(cx) }) }
    /// On opening, according to the setting: updates by itself (default), only tells, or doesn't check. Off the interface, and silent without internet.
    fn novidades(&mut self, cx: &mut Context<Self>) { let sozinho = match &*self.ajustes.valor("procurar_atualizacao", "1") { "1" => true, "avisar" => false, _ => return }; self.fundo(cx, move || dados::versao_nova(sozinho), |s, r, _| if let Ok(Some(n)) = r { s.atualizacao = Some(n) }) }
    /// The button in the settings: only checks, and says what it found.
    fn procurar_versao(&mut self, cx: &mut Context<Self>) { if let Some(Novidade::Pronta(v)) = &self.atualizacao { let t = format!("Version {v} is already installed. Close and reopen the launcher."); return self.avisar(t, cx) }
        self.fundo(cx, || dados::versao_nova(false), |s, r, cx| match r { Ok(Some(Novidade::Saiu(v))) => { s.avisar(format!("Version {v} is out. Update from the home screen."), cx); if s.atualizacao.is_none() { s.atualizacao = Some(Novidade::Saiu(v)) } } Ok(_) => s.avisar("You already have the latest version.", cx), Err(e) => s.avisar(e, cx) }) }
    /// Click on the line in the home screen.
    fn atualizar(&mut self, cx: &mut Context<Self>) { match &self.atualizacao { Some(Novidade::Pronta(_)) => return match dados::reabrir() { Ok(()) => cx.quit(), Err(e) => self.avisar(e, cx) }, None => return, _ => {} }
        if self.ocupado { return } self.ocupado = true; cx.notify(); self.fundo(cx, || dados::pedir(&["--atualizar"]), |s, r, cx| { s.ocupado = false; match r { Ok(v) => s.atualizacao = Some(Novidade::Pronta(v.lines().last().unwrap_or("").into())), Err(e) => s.avisar(e, cx) } }) }

    // ---- pieces
    fn botao(&self, id: impl Into<SharedString>, texto: impl Into<SharedString>, forte: bool) -> Stateful<Div> {
        let (a, b) = if forte { (AZUL, 0x6e6ef5) } else { (CARTAO, REALCE) };
        div().id(id.into()).flex().items_center().justify_center().gap_2().px_4().h(px(36.)).rounded_full().bg(rgb(a)).hover(move |d| d.bg(rgb(b))).cursor_pointer().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child(texto.into())
    }
    fn chave(&self, k: &'static str, titulo: &'static str, sub: &'static str, padrao: bool, cx: &mut Context<Self>) -> AnyElement {
        let on = self.ajustes.valor(k, if padrao { "1" } else { "0" }) == "1";
        linha(titulo, sub).id(k).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.mudar(k, if on { "0" } else { "1" }, cx)))
            .child(div().flex_none().w(px(44.)).h(px(24.)).rounded_full().p(px(3.)).flex().bg(rgb(if on { AZUL } else { 0x55555e })).when(on, |d| d.justify_end()).child(div().size(px(18.)).rounded_full().bg(rgb(0xffffff)))).into_any_element()
    }
    fn opcoes(&self, k: &'static str, titulo: &'static str, sub: &'static str, padrao: &'static str, v: Vec<(String, String)>, cx: &mut Context<Self>) -> AnyElement {
        let atual = self.ajustes.valor(k, padrao);
        div().flex().flex_col().gap_2().p_4().child(div().font_weight(FontWeight::MEDIUM).child(titulo)).when(!sub.is_empty(), |d| d.child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child(sub)))
            .child(div().flex().flex_wrap().gap_2().children(v.into_iter().map(|(val, nome)| { let eh = val == atual;
                div().id(SharedString::from(format!("{k}-{val}"))).px_3().py(px(6.)).rounded_full().text_size(px(13.)).cursor_pointer().bg(rgb(if eh { AZUL } else { CARTAO })).when(!eh, |d| d.hover(|d| d.bg(rgb(REALCE)))).child(nome).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.mudar(k, &val, cx))) }))).into_any_element()
    }
    fn retrato(&self, c: &Conta, t: f32) -> Div {
        let i = c.rotulo().chars().next().unwrap_or('?').to_uppercase().to_string(); let cor = [0x5b5bea, 0xd0508f, 0xc9703a, 0x2f9e77, 0x3a86c9][c.perfil.bytes().map(|b| b as usize).sum::<usize>() % 5];
        div().flex_none().size(px(t)).rounded_full().bg(rgb(cor)).flex().items_center().justify_center().text_size(px(t * 0.45)).font_weight(FontWeight::BOLD).child(i)
    }
    fn cartao(&self, i: usize, j: &Jogo, busca: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = j.lugar; let sub = if j.ultima != 0 { format!("{} · {}", dados::duracao(j.segundos), dados::quando(j.ultima, dados::agora())) } else if busca { String::new() } else { "Popular now".into() };
        div().id(SharedString::from(format!("{}{i}", if busca { "a" } else { "j" }))).flex_none().w(px(216.)).flex().flex_col().gap_1().p_2().rounded(px(14.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| if l != 0 { s.jogar(Some(format!("roblox://experiences/start?placeId={l}")), cx) }))
            .child(div().relative().w(px(200.)).h(px(112.)).rounded(px(10.)).overflow_hidden().bg(rgb(CARTAO)).when_some(j.capa.clone().filter(|p| dados::existe(p)), |d, p| d.child(img(p).size_full().object_fit(ObjectFit::Cover).rounded(px(10.))))
                .when(j.jogando > 0, |d| d.child(div().absolute().left(px(7.)).bottom(px(7.)).px_2().py(px(2.)).rounded_full().bg(rgba(0x000000b8)).text_size(px(11.5)).child(format!("{} playing", dados::milhar(j.jogando))))))
            .child(div().w_full().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(if j.nome.is_empty() { format!("Game {}", j.lugar) } else { j.nome.clone() }))
            .child(div().text_size(px(12.)).text_color(rgb(FRACO)).child(sub)).into_any_element()
    }

    // ---- top bar
    fn barra(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let c = self.conta(); let red = |id: &'static str, i: &'static str| div().id(id).size(px(32.)).rounded_full().flex().items_center().justify_center().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(icone(i, 18., 0xe8e8ee)); let nossa = matches!(w.window_decorations(), Decorations::Client { .. });
        let solta = |d: Stateful<Div>| d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        div().flex().flex_none().items_center().h(px(48.)).px_2().gap_1().on_mouse_down(MouseButton::Left, |e, w, _| if e.click_count == 2 { w.zoom_window() } else { w.start_window_move() })
            .child(if self.tela == Tela::Inicio { solta(div().id("conta").flex().items_center().gap_2().h(px(34.)).pl_1().pr_3().rounded_full().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(self.retrato(c, 26.)).child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(c.rotulo())).child(icone("seta", 14., 0xc8c8d0))).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.sobre = if s.sobre == Sobre::Contas { Sobre::Nada } else { Sobre::Contas }; cx.notify() })) }
                else { solta(red("voltar", "voltar")).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.tela = Tela::Inicio; cx.notify() })) })
            .child(div().flex_1().flex().justify_center().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).when(self.tela == Tela::Ajustes, |d| d.child("Settings")))
            .child(solta(red("menu", "menu")).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.sobre = if s.sobre == Sobre::Menu { Sobre::Nada } else { Sobre::Menu }; cx.notify() })))
            .when(nossa, |d| d.child(solta(red("minimizar", "minimizar")).on_click(|_, w, _| w.minimize_window())).child(solta(red("fechar", "fechar")).bg(rgb(CARTAO)).on_click(|_, w, _| w.remove_window())))
    }
    fn inicio(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let c = self.conta(); let aberto = self.jogando.iter().any(|j| j.perfil == c.perfil); let r = match w.window_decorations() { Decorations::Client { tiling } if !tiling.is_tiled() => px(13.), _ => px(0.) }; let baixo = w.viewport_size().height < px(620.); let lado = if baixo { 230. } else { 300. };
        let v = match &self.roblox { Some(v) => format!("Roblox {v}"), None => "Roblox will be downloaded when you click Play".into() };
        div().flex().flex_col().flex_1().min_h_0()
            .child(div().flex().flex_1().min_h_0().items_center().px(px(44.)).gap_4()
                .child(div().flex().flex_col().flex_1().min_w_0().gap_1()
                    .child(div().text_size(px(46.)).line_height(px(52.)).font_weight(FontWeight::EXTRA_BOLD).child("camada-android"))
                    .child(div().text_size(px(15.)).child(format!("Version {}", env!("CARGO_PKG_VERSION")))).child(div().text_size(px(13.5)).text_color(rgb(FRACO)).child(v))
                    .child(div().flex().gap_3().pt_5()
                        .child(self.botao("jogar", if aberto { "Running" } else { "Play" }, true).h(px(44.)).px_6().text_size(px(16.)).when(aberto, |d| d.opacity(0.6)).when(!aberto, |d| d.child(icone("jogar", 16., 0xffffff))).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.jogar(None, cx))))
                        .child(self.botao("entrar", "Join…", false).h(px(44.)).px_5().text_size(px(16.)).child(icone("elo", 17., 0xffffff)).on_click(cx.listener(|s, _: &ClickEvent, w, cx| { s.sobre = Sobre::Entrar; s.achados.clear(); let f = s.busca.read(cx).foco.clone(); f.focus(w, cx); cx.notify() }))))
                    .when_some(self.isolamento.clone().filter(|_| self.ajustes.valor("sandbox", "1") == "1"), |d, m| d.child(div().id("isolamento").mt_4().px_3().py_2().rounded(px(10.)).bg(rgb(0x5a3a1c)).text_size(px(13.)).cursor_pointer().hover(|d| d.bg(rgb(0x6b4724))).child(format!("Roblox will open without the sandbox: {m} Click to see how to fix it.")).on_click(|_, _, cx| cx.open_url(AJUDA_ISOLAMENTO))))
                    .when_some(self.atualizacao.clone(), |d, v| d.child(div().id("nova").mt_4().px_3().py_2().rounded(px(10.)).bg(rgb(PAINEL)).text_size(px(13.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(match v { _ if self.ocupado => "Updating…".to_string(), Novidade::Saiu(v) => format!("Version {v} is out. Click to update."), Novidade::Espera(v) => format!("Version {v} is downloaded and goes in when Roblox closes."), Novidade::Pronta(v) => format!("Updated to {v}. Click to reopen the launcher.") }).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.atualizar(cx))))))
                .child(div().relative().flex_none().size(px(lado)).child(img("logo.svg").size_full()).when_some(self.avatar.clone(), |d, p| d.child(img(p).absolute().left(px(lado * 0.17)).top(px(-lado * 0.06)).size(px(lado * 0.66)).object_fit(ObjectFit::Contain)))))
            .child(div().flex_none().flex().flex_col().rounded_b(r).bg(rgb(PAINEL)).border_t_1().border_color(rgb(0x34343a)).px(px(24.)).pt_3().pb_3().gap_1()
                .child(div().px_2().text_size(px(16.)).font_weight(FontWeight::BOLD).child(if self.tem_recentes { "Continue playing" } else { "Popular right now" }))
                .child(div().id("jogos").flex().gap_1().h(px(174.)).overflow_x_scroll().children(self.jogos.iter().enumerate().map(|(i, j)| self.cartao(i, j, false, cx))).when(self.jogos.is_empty(), |d| d.items_center().justify_center().text_color(rgb(FRACO)).text_size(px(13.)).child(if self.carregando { "Loading…" } else { "No connection to Roblox" }))))
    }
    fn configuracoes(&self, cx: &mut Context<Self>) -> Div {
        let par = |v: &[(&str, &str)]| v.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
        let abas = [(Aba::Geral, "General"), (Aba::Graficos, "Graphics and window"), (Aba::Contas, "Accounts"), (Aba::Capturas, "Captures"), (Aba::Plugins, "Plugins"), (Aba::Ferramentas, "Tools")];
        let g = |v: Vec<AnyElement>| div().flex().flex_col().rounded(px(14.)).overflow_hidden().bg(rgb(PAINEL)).children(v); let t = |s: &'static str| div().pt_3().px_1().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(FRACO)).child(s);
        let acao = |s: &Self, id: &'static str, nome: &'static str| s.botao(id, nome, false).when(s.ocupado, |d| d.opacity(0.5));
        let corpo = match self.aba {
            Aba::Geral => div().child(t("Game")).child(g(vec![self.chave("antiafk", "Anti-AFK", "Presses a harmless key every 2 minutes so games don't kick you for being idle.", true, cx), self.chave("reconectar", "Rejoin the game after your internet drops", "Only acts if this computer's internet dropped; being kicked doesn't count.", true, cx), self.chave("avisos", "System notifications", "Screenshot saved, recording ready, internet dropped or came back, link copied.", true, cx), self.chave("gamemode", "GameMode", "Uses Feral GameMode, if installed.", true, cx)]))
                .child(t("Sound and voice")).child(g(vec![self.opcoes("saida_som", "Sound output", "Changes right away, even with the game open. Choose it here: the list in Roblox's menu is fixed and only shows the default.", "auto", self.aparelhos("saida_som", false), cx), self.chave("microfone", "Microphone in voice chat", "When off, the game gets silence.", true, cx), self.opcoes("entrada_som", "Microphone", "", "auto", self.aparelhos("entrada_som", true), cx),
                    linha("Test the microphone", "Click and speak for a second. Nothing is kept or sent.").child(acao(self, "mic", if self.ocupado { "Listening…" } else { "Test" }).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--testar-microfone"], cx)))).into_any_element()]))
                .child(t("Mouse and gamepad")).child(g(vec![self.chave("mouse_bruto", "No mouse acceleration in the camera", "", true, cx), self.chave("vibracao", "Gamepad vibration", "In games that use vibration.", true, cx), self.chave("movimento", "Tilt to play (experimental)", "Gives the game the motion sensor of a convertible laptop or a PlayStation pad. It is only read while this is on.", false, cx)]))
                .child(t("Security")).child(g(vec![self.chave("sandbox", "Isolate Roblox from the rest of the system", "Recommended. Uses bubblewrap.", true, cx), self.chave("chaveiro", "Keep the session encrypted in the system keyring", "Uses KWallet or GNOME Keyring. The system may ask for the keyring password when the game opens.", false, cx)]))
                .child(t("Launcher")).child(g(vec![self.opcoes("procurar_atualizacao", "New versions of camada-android", "Automatic: downloads and checks it when the launcher opens, and never swaps while Roblox is open. The previous program is kept.", "1", par(&[("1", "Update automatically"), ("avisar", "Only tell me"), ("0", "Don't check")]), cx)])),
            Aba::Graficos => { let mut gp = par(&[("auto", "Automatic")]); gp.extend(self.gpus.iter().filter(|x| !matches!(&*x.1, "processor" | "processador")).map(|x| (x.0.clone(), x.0.clone()))); let mut mo = par(&[("auto", "System default")]); mo.extend(self.monitores.iter().map(|x| (x.0.clone(), format!("{} ({})", x.0, x.1))));
                div().child(t("Image")).child(g(vec![self.opcoes("perfil_grafico", "Graphics profile", "Applies Roblox's own quality options the next time it opens.", "manual", par(&[("manual", "As in the game"), ("desempenho", "Performance"), ("equilibrado", "Balanced"), ("qualidade", "Quality")]), cx), self.opcoes("graficos", "Renderer", "", "auto", par(&[("auto", "Vulkan"), ("opengl", "OpenGL")]), cx),
                    self.opcoes("apresentacao", "Sync", "Mailbox avoids tearing with little delay; Immediate responds faster.", "auto", par(&[("auto", "Automatic"), ("mailbox", "Mailbox"), ("immediate", "Immediate"), ("fifo", "VSync")]), cx), self.opcoes("gpu", "Graphics card (Vulkan)", "", "auto", gp, cx)]))
                    .child(t("Window")).child(g(vec![self.chave("tela_cheia", "Open in full screen", "Alt+Enter or F11 toggles it during the game.", false, cx), self.opcoes("monitor", "Monitor for full screen", "", "auto", mo, cx), self.opcoes("escala", "Interface size", "", "auto", par(&[("auto", "System default"), ("1", "100%"), ("1.25", "125%"), ("1.5", "150%"), ("2", "200%")]), cx)]))
                    .child(t("Performance")).child(g(vec![self.opcoes("fps", "Maximum frame rate (FPS)", "Experimental target when the game opens. Use F8 to check the real FPS.", "240",
                        par(&[("0", "Game"), ("30", "30"), ("60", "60"), ("90", "90"), ("120", "120"), ("144", "144"), ("165", "165"), ("180", "180"), ("240", "240 FPS")]), cx),
                        self.opcoes("fps_fundo", "FPS while the window is in the background", "Applies after 3 s in another window.", "30", par(&[("5", "5"), ("15", "15"), ("30", "30"), ("0", "Don't reduce")]), cx), self.chave("medidor", "Show the overlay on opening", "FPS, CPU, GPU, memory and ping. F8 shows or hides it; F12 takes a screenshot; Shift+F12 records.", false, cx)])) }
            Aba::Contas => div().child(t("Your accounts")).child(g(self.contas.iter().enumerate().map(|(i, c)| { let sub = if c.usuario.is_empty() { "Not logged in yet".into() } else { format!("@{} · {}", c.usuario, c.profile()) };
                    div().id(SharedString::from(format!("conta-{i}"))).flex().items_center().gap_3().p_3().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(self.retrato(c, 36.)).child(div().flex_1().child(div().font_weight(FontWeight::MEDIUM).child(c.rotulo())).child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child(sub))).when(i == self.atual, |d| d.child(icone("certo", 18., 0x9d9dff))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.escolher(i, cx))).into_any_element() }).collect()))
                .when(!self.conta().usuario.is_empty(), |d| d.child(div().flex().items_center().gap_3().child(self.botao("sair", if self.sair { "Click again to confirm".to_string() } else { format!("Log out of {}", self.conta().rotulo()) }, false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.sair_da_conta(cx)))).when(self.sair, |d| d.child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child("You will have to log in to this account again."))))).child(t("Add account")).child(div().flex().items_center().gap_2().child(div().flex().flex_1().px_4().rounded_full().bg(rgb(PAINEL)).child(self.nova.clone())).child(self.botao("criar", "Create", true).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let t = s.nova.read(cx).texto.clone(); s.criar_conta(&t, cx) }))))
                .child(div().px_1().text_size(px(12.5)).text_color(rgb(FRACO)).child("Each account has its own session and data, and several can be open at the same time.")),
            Aba::Capturas => div().child(t("Your captures")).child(if self.capturas.is_empty() { div().p_4().rounded(px(14.)).bg(rgb(PAINEL)).text_size(px(13.5)).text_color(rgb(FRACO)).child("None yet. In the game, F12 takes a screenshot and Shift+F12 records. Pictures saved by Roblox show up here too.") } else { div().flex().flex_wrap().p_2().rounded(px(14.)).bg(rgb(PAINEL)).children(self.capturas.iter().enumerate().map(|(i, c)| self.captura(i, c, cx))) })
                .child(div().px_1().text_size(px(12.5)).text_color(rgb(FRACO)).child("Click to open. To share, drag one to Discord or to the browser; if that doesn't work on your desktop, use Folder.")).child(div().flex().child(self.botao("pcap", "Open the folder", false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| if let Some(p) = &s.pasta { let _ = std::fs::create_dir_all(p); cx.open_with_system(p) })))),
            Aba::Plugins => div().child(t("Installed plugins")).child(if self.plugins.is_empty() { div().p_4().rounded(px(14.)).bg(rgb(PAINEL)).text_size(px(13.5)).text_color(rgb(FRACO)).child(format!("None. Put the plugin's folder in {}", dados::base().join("plugins").display())) } else { g(self.plugins.iter().map(|(n, p, on)| { let (n, on) = (n.clone(), *on); linha(n.clone(), p.clone()).child(self.botao(format!("pl-{n}"), if on { "Disable" } else { "Allow and enable" }, !on).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| { let a = format!("--plugin-{}={n}", if on { "desativar" } else { "ativar" });
                    let t = cx.background_executor().spawn(async move { dados::pedir(&[&a]) }); cx.spawn(async move |eu, cx| { let r = t.await; let _ = eu.update(cx, |s, cx| { if let Err(e) = r { s.avisar(e, cx) } s.ler_plugins(cx) }); }).detach() }))).into_any_element() }).collect()) }),
            Aba::Ferramentas => div().child(t("Bring settings from another program")).child(g(vec![linha("Sober", "Preferences only: accounts and fflags aren't copied.").child(acao(self, "sober", "Import").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--importar=sober"], cx)))).into_any_element(), linha("Cordial", "Preferences only.").child(acao(self, "cordial", "Import").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--importar=cordial"], cx)))).into_any_element()]))
                .child(t("Integrations")).child(g(vec![linha("Steam", "Creates a shortcut in your library. Close Steam first.").child(acao(self, "steam", "Add").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--steam"], cx)))).into_any_element()]))
                .child(t("Versions")).child(g(vec![linha("camada-android", concat!("Version ", env!("CARGO_PKG_VERSION"))).child(acao(self, "versao", "Check for updates").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.procurar_versao(cx)))).into_any_element(), linha("Roblox", self.roblox.clone().unwrap_or("not installed yet".into())).child(acao(self, "rbx", "Update").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--instalar"], cx)))).child(acao(self, "rbxv", "Previous version").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--voltar-versao"], cx)))).into_any_element()]))
                .child(t("Folders")).child(div().flex().gap_2().child(self.botao("pdados", "Open the data folder", false).on_click(|_, _, cx| { let b = dados::base(); let _ = std::fs::create_dir_all(&b); cx.open_with_system(&b) })).child(self.botao("prel", "Recorded crashes", false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let p = s.conta().pasta().join("falhas"); if p.is_dir() { cx.open_with_system(&p) } else { s.avisar("No crash recorded in this account.", cx) } })))),
        };
        div().flex().flex_1().min_h_0().gap_4().px_4().pb_3()
            .child(div().flex_none().w(px(180.)).flex().flex_col().gap_1().children(abas.map(|(a, n)| div().id(n).px_3().py_2().rounded(px(10.)).text_size(px(14.)).cursor_pointer().when(a == self.aba, |d| d.bg(rgb(CARTAO)).font_weight(FontWeight::SEMIBOLD)).hover(|d| d.bg(rgb(CARTAO))).child(n).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| { s.aba = a; if a == Aba::Capturas { s.ver_capturas(cx) } cx.notify() })))))
            .child(div().id("rolar").flex_1().min_w_0().h_full().overflow_y_scroll().child(corpo.flex().flex_col().gap_2().pb_4()))
    }
    fn por_cima(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let fecha = cx.listener(|s: &mut Self, _: &gpui::MouseDownEvent, _, cx| { s.sobre = Sobre::Nada; cx.notify() });
        let caixa = || div().occlude().absolute().flex().flex_col().p_1().gap(px(2.)).rounded(px(14.)).bg(rgb(0x303036)).border_1().border_color(rgb(0x45454d)).shadow_lg(); let item = |id: SharedString| div().id(id).flex().items_center().gap_3().px_3().py_2().rounded(px(10.)).text_size(px(14.)).cursor_pointer().hover(|d| d.bg(rgb(REALCE)));
        let vai = |a: Aba| cx.listener(move |s: &mut Self, _: &ClickEvent, _, cx| { s.sobre = Sobre::Nada; s.tela = Tela::Ajustes; s.aba = a; if a == Aba::Capturas { s.ver_capturas(cx) } cx.notify() });
        Some(match self.sobre { Sobre::Nada => return None,
            Sobre::Contas => caixa().top(px(48.)).left(px(10.)).w(px(260.)).on_mouse_down_out(fecha).children(self.contas.iter().enumerate().map(|(i, c)| item(format!("c{i}").into()).child(self.retrato(c, 28.)).child(div().flex_1().min_w_0().child(div().truncate().child(c.rotulo())).when(!c.usuario.is_empty(), |d| d.child(div().truncate().text_size(px(12.)).text_color(rgb(FRACO)).child(format!("@{}", c.usuario))))).when(i == self.atual, |d| d.child(icone("certo", 16., 0x9d9dff))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.escolher(i, cx))))).child(item("cm".into()).child(icone("mais", 18., 0xe8e8ee)).child("Add account").on_click(vai(Aba::Contas))).into_any_element(),
            Sobre::Menu => caixa().top(px(48.)).right(px(10.)).w(px(230.)).on_mouse_down_out(fecha).children([(Aba::Geral, "Settings"), (Aba::Graficos, "Graphics and window"), (Aba::Contas, "Accounts"), (Aba::Capturas, "Captures"), (Aba::Plugins, "Plugins"), (Aba::Ferramentas, "Tools")].map(|(a, n)| item(format!("m-{n}").into()).child(n).on_click(vai(a)))).into_any_element(),
            Sobre::Entrar => div().occlude().absolute().inset_0().bg(rgba(0x000000a0)).flex().justify_center().items_start().pt(px(70.)).child(div().w(px(700.)).max_w_full().mx_4().p_4().rounded(px(18.)).bg(rgb(0x2b2b30)).border_1().border_color(rgb(0x45454d)).shadow_lg().flex().flex_col().gap_3().on_mouse_down_out(fecha)
                .child(div().flex().items_center().gap_3().px_4().rounded_full().bg(rgb(CARTAO)).child(icone("busca", 18., FRACO)).child(self.busca.clone()).child(self.botao("ir", "Go", true).h(px(30.)).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let t = s.busca.read(cx).texto.clone(); s.procurar(t, cx) }))))
                .when(self.buscando, |d| d.child(div().p_4().text_color(rgb(FRACO)).child("Searching…"))).when(!self.achados.is_empty(), |d| d.child(div().id("achados").flex().flex_wrap().max_h(px(370.)).overflow_y_scroll().children(self.achados.iter().enumerate().map(|(i, j)| self.cartao(i, j, true, cx)))))).into_any_element() })
    }
}
fn linha(titulo: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
    let sub: SharedString = sub.into(); div().flex().items_center().gap_3().p_4().child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::MEDIUM).child(titulo.into())).when(!sub.is_empty(), |d| d.child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child(sub))))
}
fn borda(p: Point<Pixels>, m: Pixels, t: Size<Pixels>) -> Option<ResizeEdge> {
    let (a, b, c, d) = (p.y < m, p.y > t.height - m, p.x < m, p.x > t.width - m);
    Some(match (a, b, c, d) { (true, _, true, _) => ResizeEdge::TopLeft, (true, _, _, true) => ResizeEdge::TopRight, (_, true, true, _) => ResizeEdge::BottomLeft, (_, true, _, true) => ResizeEdge::BottomRight, (true, ..) => ResizeEdge::Top, (_, true, ..) => ResizeEdge::Bottom, (_, _, true, _) => ResizeEdge::Left, (.., true) => ResizeEdge::Right, _ => return None })
}
impl Render for Launcher {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = px(10.); let (nossa, solta) = match w.window_decorations() { Decorations::Client { tiling } => (true, !tiling.is_tiled()), _ => (false, false) }; w.set_client_inset(if solta { m } else { px(0.) }); let r = if solta { px(14.) } else { px(0.) };
        let corpo = div().relative().size_full().flex().flex_col().overflow_hidden().rounded(r).bg(rgb(FUNDO)).text_color(rgb(0xf4f4f8)).font_family(self.fonte.clone()).text_size(px(14.5)).cursor(CursorStyle::Arrow)
            .when(solta, |d| d.border_1().border_color(rgb(0x3c3c43)).shadow(vec![gpui::BoxShadow::new(px(0.), px(2.), Hsla { h: 0., s: 0., l: 0., a: 0.45 }).blur_radius(m / 1.5)])).on_mouse_move(|_, _, cx| cx.stop_propagation()).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(self.tela == Tela::Inicio, |d| d.bg(linear_gradient(160., linear_color_stop(rgb(0x28262f), 0.), linear_color_stop(rgb(0x1f1f23), 1.))))
            .child(self.barra(w, cx)).child(if self.tela == Tela::Inicio { self.inicio(w, cx) } else { self.configuracoes(cx) }).children(self.por_cima(cx))
            .when_some(self.aviso.clone(), |d, t| d.child(div().absolute().bottom(px(18.)).left_0().right_0().flex().justify_center().child(div().occlude().id("aviso").max_w(px(620.)).px_4().py_2().rounded(px(14.)).bg(rgb(0x3d3d45)).border_1().border_color(rgb(0x55555e)).shadow_lg().text_size(px(13.5)).child(t).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.aviso = None; cx.notify() })))));
        div().id("fora").size_full().bg(transparent_black()).when(nossa && solta, |d| d.p(m)
            .child(canvas(|_, w, _| w.insert_hitbox(Bounds::new(point(px(0.), px(0.)), w.window_bounds().get_bounds().size), HitboxBehavior::Normal), move |_, h, w, _| { let Some(b) = borda(w.mouse_position(), m, w.window_bounds().get_bounds().size) else { return };
                w.set_cursor_style(match b { ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown, ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight, ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight, _ => CursorStyle::ResizeUpRightDownLeft }, &h) }).size_full().absolute())
            .on_mouse_move(|_, w, _| w.refresh()).on_mouse_down(MouseButton::Left, move |e, w, _| if let Some(b) = borda(e.position, m, w.window_bounds().get_bounds().size) { w.start_window_resize(b) })).child(corpo)
    }
}
fn main() {
    let mut a = std::env::args().skip(1);
    match a.next().as_deref() { Some("--versao" | "--version") => { println!("camada-launcher {}", env!("CARGO_PKG_VERSION")); return } // links and options are the engine's business: the launcher gets out of the way
        Some(_) => { use std::os::unix::process::CommandExt; eprintln!("error: {}", Command::new(dados::motor()).args(std::env::args_os().skip(1)).exec()); std::process::exit(1) } None => {} }
    gpui_platform::application().with_assets(Arte).run(|cx: &mut App| {
        let b = Bounds::centered(None, size(px(980.), px(680.)), cx);
        let r = cx.open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(b)), titlebar: Some(gpui::TitlebarOptions { title: Some("camada-android".into()), ..Default::default() }), app_id: Some(std::env::var("FLATPAK_ID").unwrap_or("camada-android".into())), window_min_size: Some(size(px(760.), px(540.))), window_background: WindowBackgroundAppearance::Transparent, window_decorations: Some(WindowDecorations::Client), ..Default::default() }, |w, cx| cx.new(|cx| Launcher::novo(w, cx)));
        cx.spawn(async move |cx| { let r = r.await; cx.update(|cx| match r { Ok(_) => cx.activate(true), Err(e) => { eprintln!("error: couldn't open the window: {e}"); cx.quit() } }) }).detach();
    });
}
use std::process::Command;
