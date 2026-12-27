//! Launcher do camada-android, em Rust com GPUI.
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
/// (nome, resto da linha, ativo)
type Plugin = (String, String, bool);

struct Launcher {
    tela: Tela, aba: Aba, sobre: Sobre, ajustes: Ajustes, contas: Vec<Conta>, atual: usize, avatar: Option<PathBuf>, roblox: Option<String>, jogos: Vec<Jogo>, tem_recentes: bool, carregando: bool,
    achados: Vec<Jogo>, buscando: bool, busca: Entity<Campo>, nova: Entity<Campo>, jogando: Vec<Jogando>, aviso: Option<SharedString>, serie: usize, gpus: Vec<(String, String)>, monitores: Vec<(String, String)>, /* microfone?, nome interno, descrição */ sons: Vec<(bool, String, String)>, capturas: Vec<Captura>, pasta: Option<PathBuf>, plugins: Vec<Plugin>, atualizacao: Option<Novidade>, isolamento: Option<String>, sair: bool, ocupado: bool, fonte: SharedString,
}

const AJUDA_ISOLAMENTO: &str = "https://github.com/PLNastalli/camada-android#ubuntu-2404-and-the-sandbox";
const ABERTO: &str = "O Roblox já está aberto nesta conta, em outra janela. Clique em Jogar de novo para fechar e abrir outra vez.";
impl Launcher {
    fn novo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let eu = cx.entity().downgrade(); let eu2 = eu.clone();
        let busca = cx.new(|cx| Campo::novo("Procure um jogo ou cole um link do Roblox", cx).ao_enter(move |t, _, cx| { let t = t.to_string(); let _ = eu.update(cx, |s, cx| s.procurar(t, cx)); }));
        let nova = cx.new(|cx| Campo::novo("nome da conta (letras, números, - e _)", cx).ao_enter(move |t, _, cx| { let t = t.to_string(); let _ = eu2.update(cx, |s, cx| s.criar_conta(&t, cx)); }));
        let nomes = cx.text_system().all_font_names(); let fonte = ["Inter", "Adwaita Sans", "Cantarell", "Noto Sans", "Ubuntu", "DejaVu Sans"].into_iter().find(|f| nomes.iter().any(|n| n == f)).unwrap_or("sans-serif").into();
        let ajustes = Ajustes::ler(); let contas = dados::contas(); let ult = ajustes.valor("conta", "principal"); let atual = contas.iter().position(|c| c.perfil == ult).unwrap_or(0);
        let mut s = Launcher { tela: Tela::Inicio, aba: Aba::Geral, sobre: Sobre::Nada, ajustes, contas, atual, avatar: None, roblox: dados::roblox(), jogos: vec![], tem_recentes: false, carregando: false, achados: vec![], buscando: false, busca, nova, jogando: vec![], aviso: None, serie: 0, gpus: vec![], monitores: vec![], sons: vec![], capturas: vec![], pasta: None, plugins: vec![], atualizacao: None, isolamento: None, sair: false, ocupado: false, fonte };
        match std::env::var("CAMADA_LAUNCHER_TELA").as_deref() { Ok("graficos") => { s.tela = Tela::Ajustes; s.aba = Aba::Graficos } Ok("geral") => s.tela = Tela::Ajustes, Ok("contas") => { s.tela = Tela::Ajustes; s.aba = Aba::Contas } Ok("ferramentas") => { s.tela = Tela::Ajustes; s.aba = Aba::Ferramentas } Ok("capturas") => { s.tela = Tela::Ajustes; s.aba = Aba::Capturas; s.ver_capturas(cx) } Ok("plugins") => { s.tela = Tela::Ajustes; s.aba = Aba::Plugins } _ => {} }
        s.carregar(cx); s.sondar(cx); s.fundo(cx, dados::limpar, |_, _, _| {}); s.novidades(cx);
        cx.observe_window_activation(window, |s, w, cx| if w.is_window_active() { s.reler(cx) }).detach(); s
    }
    /// Roda `f` fora da interface e entrega o resultado a `g`.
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
    /// O padrão do sistema, os aparelhos ligados e, se for o caso, o escolhido que não está ligado agora.
    fn aparelhos(&self, k: &str, mic: bool) -> Vec<(String, String)> { let mut v = vec![("auto".to_string(), "O do sistema".to_string())]; v.extend(self.sons.iter().filter(|s| s.0 == mic).map(|s| (s.1.clone(), s.2.clone()))); let a = self.ajustes.valor(k, "auto"); if !v.iter().any(|x| x.0 == a) { v.push((a, "O escolhido (desligado agora)".into())) } v }
    /// Lista as capturas e depois põe as miniaturas, uma a uma.
    fn ver_capturas(&mut self, cx: &mut Context<Self>) { self.fundo(cx, || dados::pedir(&["--pasta-de-capturas"]).ok().map(|p| { let p = PathBuf::from(p); (dados::capturas(&p), p) }), |s, r, cx| { let Some((v, p)) = r else { return }; s.pasta = Some(p); let velhas = std::mem::take(&mut s.capturas); s.capturas = v.into_iter().map(|mut c| { c.mini = velhas.iter().find(|x| x.arq == c.arq).and_then(|x| x.mini.clone()); c }).collect(); s.miniaturas(cx) }) }
    fn miniaturas(&mut self, cx: &mut Context<Self>) { let faltam: Vec<Captura> = self.capturas.iter().filter(|c| c.mini.is_none()).cloned().collect(); if faltam.is_empty() { return } let e = cx.background_executor().clone();
        cx.spawn(async move |eu, cx| { for c in faltam { let arq = c.arq.clone(); let Some(m) = e.spawn(async move { dados::miniatura(&c) }).await else { continue }; if eu.update(cx, |s, cx| { if let Some(x) = s.capturas.iter_mut().find(|x| x.arq == arq) { x.mini = Some(m) } cx.notify() }).is_err() { break } } }).detach(); }
    fn captura(&self, i: usize, c: &Captura, cx: &mut Context<Self>) -> AnyElement { let (a, b, d) = (c.arq.clone(), c.arq.clone(), c.arq.clone());
        div().id(SharedString::from(format!("cap{i}"))).flex_none().w(px(216.)).flex().flex_col().gap_1().p_2().rounded(px(14.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_with_system(&a)))
            // arrastar para fora do launcher entrega o arquivo: é assim que se compartilha com o Discord, o navegador ou a pasta
            .on_drag(d, |_, _, _, cx| cx.new(|_| gpui::Empty)).external_drag_payload(|p: &PathBuf, _, _| Some(gpui::ExternalDragPayload::Files(gpui::FileDragPaths::new([(p.clone(), false)]))))
            .child(div().relative().w(px(200.)).h(px(112.)).rounded(px(10.)).overflow_hidden().bg(rgb(CARTAO)).when_some(c.mini.clone(), |d, p| d.child(img(p).size_full().object_fit(ObjectFit::Cover).rounded(px(10.))))
                .when(c.video, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(div().size(px(38.)).rounded_full().bg(rgba(0x000000a8)).flex().items_center().justify_center().child(icone("jogar", 18., 0xffffff))))))
            .child(div().flex().items_center().child(div().flex_1().text_size(px(13.)).child(c.quando.clone())).child(div().id(SharedString::from(format!("onde{i}"))).px_2().py(px(2.)).rounded_full().text_size(px(12.)).text_color(rgb(FRACO)).hover(|d| d.bg(rgb(REALCE))).child("Pasta").on_click(cx.listener(move |_, _: &ClickEvent, _, cx| { cx.stop_propagation(); cx.reveal_path(&b) })))).into_any_element() }
    fn ler_plugins(&mut self, cx: &mut Context<Self>) { self.fundo(cx, || dados::pedir(&["--plugins"]).unwrap_or_default(), |s, t, _| s.plugins = t.lines().filter_map(|l| { let (n, r) = l.split_once(": ")?; let (e, p) = r.split_once("; ")?; Some((n.into(), p.into(), e == "ativo")) }).collect()); }
    /// Ao voltar para a janela ou fechar o jogo: a conta pode ter entrado, a lista de jogos mudado, e a versão baixada já pode entrar.
    fn reler(&mut self, cx: &mut Context<Self>) { let v = dados::contas(); self.roblox = dados::roblox(); if matches!(self.atualizacao, Some(Novidade::Espera(_))) { self.novidades(cx) } if self.tela == Tela::Ajustes { self.ajustes = Ajustes::ler(); self.ler_sons(cx); if self.aba == Aba::Capturas { self.ver_capturas(cx) } } if let Some(t) = dados::voltou() { self.avisar(t, cx) } if v != self.contas { let p = self.conta().perfil.clone(); self.contas = v; self.atual = self.contas.iter().position(|c| c.perfil == p).unwrap_or(0); self.carregar(cx) } cx.notify() }
    fn escolher(&mut self, i: usize, cx: &mut Context<Self>) { self.atual = i; self.sair = false; self.sobre = Sobre::Nada; let p = self.conta().perfil.clone(); self.mudar("conta", &p, cx); self.jogos.clear(); self.carregar(cx) }
    fn mudar(&mut self, k: &str, v: &str, cx: &mut Context<Self>) {
        // outra janela pode ter mudado o arquivo (importação): parte do que está gravado
        self.ajustes = Ajustes::ler(); self.ajustes.0.insert(k.into(), v.into()); if let Err(e) = self.ajustes.gravar() { self.avisar(format!("Não consegui gravar os ajustes: {e}"), cx) } cx.notify();
        // o som troca na hora, mesmo com o jogo aberto
        if let Some(q) = match k { "saida_som" => Some("saida"), "entrada_som" => Some("microfone"), "microfone" => Some("ouvir"), _ => None } { let (c, t) = (self.contas.clone(), format!("som\t{q}\t{v}")); self.fundo(cx, move || dados::avisar_abertos(&c, &t), |_, _, _| {}) }
    }
    fn criar_conta(&mut self, n: &str, cx: &mut Context<Self>) {
        let n = n.trim(); if !dados::nome_ok(n) { return self.avisar("Use só letras sem acento, números, - e _ (até 32).", cx) } if self.contas.iter().any(|c| c.perfil == n) { return self.avisar("Já existe uma conta com esse nome.", cx) }
        if let Err(e) = std::fs::create_dir_all(dados::base().join("perfis").join(n)) { return self.avisar(format!("Não consegui criar a conta: {e}"), cx) }
        self.nova.update(cx, |c, cx| c.limpar(cx)); self.contas = dados::contas(); if let Some(i) = self.contas.iter().position(|c| c.perfil == n) { self.escolher(i, cx) } self.avisar("Conta criada. Clique em Jogar para entrar nela.", cx);
    }
    fn jogar(&mut self, link: Option<String>, cx: &mut Context<Self>) {
        let p = self.conta().perfil.clone(); self.sobre = Sobre::Nada; let pasta = self.conta().pasta();
        // já aberto (mesmo que por outro launcher): avisa; clicar de novo com o aviso na tela fecha aquele e abre outro
        let mut ja = dados::aberto(&pasta, "");
        // ainda abrindo: um segundo clique não abre outro jogo; um link espera e vai para a janela que está abrindo
        if !ja && self.jogando.iter().any(|j| j.perfil == p) { if link.is_none() { return self.avisar("O Roblox está abrindo.", cx) } ja = true }
        if ja && link.is_none() { if self.aviso.as_ref().is_none_or(|a| a != ABERTO) { return self.avisar(ABERTO, cx) }
            self.avisar("Fechando o Roblox que estava aberto...", cx); return self.fundo(cx, move || dados::fechar(&pasta), |s, ok, cx| if ok { s.aviso = None; s.jogar(None, cx) } else { s.avisar("Ele não respondeu. Feche a janela do Roblox pela barra de tarefas.", cx) }) }
        match dados::jogar(&p, link.as_deref()) {
            Err(e) => self.avisar(e, cx),
            // com o jogo aberto, o processo novo só entrega o link e termina
            Ok(mut f) => { if !ja { self.jogando.push(Jogando { perfil: p.clone() }) } else { self.avisar("Link enviado ao Roblox aberto.", cx) }
                self.fundo(cx, move || f.wait().is_ok_and(|s| s.success()), move |s, bem, cx| { if ja { return } s.jogando.retain(|j| j.perfil != p); s.reler(cx); s.carregar(cx); if !bem { let m = dados::motivo(); s.avisar(m, cx) } }) }
        } cx.notify()
    }
    fn procurar(&mut self, t: String, cx: &mut Context<Self>) {
        if t.trim().is_empty() { return } if let Some(l) = dados::link(&t) { self.busca.update(cx, |c, cx| c.limpar(cx)); return self.jogar(Some(l), cx) }
        self.buscando = true; self.achados.clear(); cx.notify(); self.fundo(cx, move || dados::buscar(&t), |s, v, cx| { s.buscando = false; if v.is_empty() { s.avisar("Nenhum jogo encontrado.", cx) } s.achados = v });
    }
    fn tarefa(&mut self, args: &'static [&'static str], cx: &mut Context<Self>) { if self.ocupado { return } self.ocupado = true; cx.notify(); self.fundo(cx, move || dados::pedir(args), |s, r, cx| { s.ocupado = false; s.ajustes = Ajustes::ler(); s.roblox = dados::roblox(); let t = match r { Ok(t) => t.lines().last().unwrap_or("Pronto.").to_string(), Err(e) => e }; s.avisar(t, cx) }) }
    /// O primeiro clique pergunta; o segundo apaga a sessão guardada da conta atual.
    fn sair_da_conta(&mut self, cx: &mut Context<Self>) { if !self.sair { self.sair = true; return cx.notify() } self.sair = false; let p = self.conta().perfil.clone();
        self.fundo(cx, move || { let q = format!("--perfil={p}"); if p == "principal" { dados::pedir(&["--esquecer-sessao"]) } else { dados::pedir(&["--esquecer-sessao", &q]) } }, |s, r, cx| { s.avisar(r.unwrap_or_else(|e| e), cx); s.reler(cx) }) }
    /// Ao abrir, conforme o ajuste: atualiza sozinho (padrão), só avisa ou nem procura. Fora da interface, e sem internet não diz nada.
    fn novidades(&mut self, cx: &mut Context<Self>) { let sozinho = match &*self.ajustes.valor("procurar_atualizacao", "1") { "1" => true, "avisar" => false, _ => return }; self.fundo(cx, move || dados::versao_nova(sozinho), |s, r, _| if let Ok(Some(n)) = r { s.atualizacao = Some(n) }) }
    /// O botão dos ajustes: só procura, e diz o que achou.
    fn procurar_versao(&mut self, cx: &mut Context<Self>) { if let Some(Novidade::Pronta(v)) = &self.atualizacao { let t = format!("A versão {v} já está instalada. Feche e abra o launcher."); return self.avisar(t, cx) }
        self.fundo(cx, || dados::versao_nova(false), |s, r, cx| match r { Ok(Some(Novidade::Saiu(v))) => { s.avisar(format!("A versão {v} saiu. Atualize na tela inicial."), cx); if s.atualizacao.is_none() { s.atualizacao = Some(Novidade::Saiu(v)) } } Ok(_) => s.avisar("Você já tem a versão mais recente.", cx), Err(e) => s.avisar(e, cx) }) }
    /// Clique na linha da tela inicial.
    fn atualizar(&mut self, cx: &mut Context<Self>) { match &self.atualizacao { Some(Novidade::Pronta(_)) => return match dados::reabrir() { Ok(()) => cx.quit(), Err(e) => self.avisar(e, cx) }, None => return, _ => {} }
        if self.ocupado { return } self.ocupado = true; cx.notify(); self.fundo(cx, || dados::pedir(&["--atualizar"]), |s, r, cx| { s.ocupado = false; match r { Ok(v) => s.atualizacao = Some(Novidade::Pronta(v.lines().last().unwrap_or("").into())), Err(e) => s.avisar(e, cx) } }) }

    // ---- peças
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
        let l = j.lugar; let sub = if j.ultima != 0 { format!("{} · {}", dados::duracao(j.segundos), dados::quando(j.ultima, dados::agora())) } else if busca { String::new() } else { "Popular agora".into() };
        div().id(SharedString::from(format!("{}{i}", if busca { "a" } else { "j" }))).flex_none().w(px(216.)).flex().flex_col().gap_1().p_2().rounded(px(14.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| if l != 0 { s.jogar(Some(format!("roblox://experiences/start?placeId={l}")), cx) }))
            .child(div().relative().w(px(200.)).h(px(112.)).rounded(px(10.)).overflow_hidden().bg(rgb(CARTAO)).when_some(j.capa.clone().filter(|p| dados::existe(p)), |d, p| d.child(img(p).size_full().object_fit(ObjectFit::Cover).rounded(px(10.))))
                .when(j.jogando > 0, |d| d.child(div().absolute().left(px(7.)).bottom(px(7.)).px_2().py(px(2.)).rounded_full().bg(rgba(0x000000b8)).text_size(px(11.5)).child(format!("{} jogando", dados::milhar(j.jogando))))))
            .child(div().w_full().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(if j.nome.is_empty() { format!("Jogo {}", j.lugar) } else { j.nome.clone() }))
            .child(div().text_size(px(12.)).text_color(rgb(FRACO)).child(sub)).into_any_element()
    }

    // ---- barra de cima
    fn barra(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let c = self.conta(); let red = |id: &'static str, i: &'static str| div().id(id).size(px(32.)).rounded_full().flex().items_center().justify_center().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(icone(i, 18., 0xe8e8ee)); let nossa = matches!(w.window_decorations(), Decorations::Client { .. });
        let solta = |d: Stateful<Div>| d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        div().flex().flex_none().items_center().h(px(48.)).px_2().gap_1().on_mouse_down(MouseButton::Left, |e, w, _| if e.click_count == 2 { w.zoom_window() } else { w.start_window_move() })
            .child(if self.tela == Tela::Inicio { solta(div().id("conta").flex().items_center().gap_2().h(px(34.)).pl_1().pr_3().rounded_full().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(self.retrato(c, 26.)).child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(c.rotulo())).child(icone("seta", 14., 0xc8c8d0))).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.sobre = if s.sobre == Sobre::Contas { Sobre::Nada } else { Sobre::Contas }; cx.notify() })) }
                else { solta(red("voltar", "voltar")).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.tela = Tela::Inicio; cx.notify() })) })
            .child(div().flex_1().flex().justify_center().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).when(self.tela == Tela::Ajustes, |d| d.child("Ajustes")))
            .child(solta(red("menu", "menu")).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { s.sobre = if s.sobre == Sobre::Menu { Sobre::Nada } else { Sobre::Menu }; cx.notify() })))
            .when(nossa, |d| d.child(solta(red("minimizar", "minimizar")).on_click(|_, w, _| w.minimize_window())).child(solta(red("fechar", "fechar")).bg(rgb(CARTAO)).on_click(|_, w, _| w.remove_window())))
    }
    fn inicio(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let c = self.conta(); let aberto = self.jogando.iter().any(|j| j.perfil == c.perfil); let r = match w.window_decorations() { Decorations::Client { tiling } if !tiling.is_tiled() => px(13.), _ => px(0.) }; let baixo = w.viewport_size().height < px(620.); let lado = if baixo { 230. } else { 300. };
        let v = match &self.roblox { Some(v) => format!("Roblox {v}"), None => "O Roblox será baixado ao clicar em Jogar".into() };
        div().flex().flex_col().flex_1().min_h_0()
            .child(div().flex().flex_1().min_h_0().items_center().px(px(44.)).gap_4()
                .child(div().flex().flex_col().flex_1().min_w_0().gap_1()
                    .child(div().text_size(px(46.)).line_height(px(52.)).font_weight(FontWeight::EXTRA_BOLD).child("camada-android"))
                    .child(div().text_size(px(15.)).child(format!("Versão {}", env!("CARGO_PKG_VERSION")))).child(div().text_size(px(13.5)).text_color(rgb(FRACO)).child(v))
                    .child(div().flex().gap_3().pt_5()
                        .child(self.botao("jogar", if aberto { "Aberto" } else { "Jogar" }, true).h(px(44.)).px_6().text_size(px(16.)).when(aberto, |d| d.opacity(0.6)).when(!aberto, |d| d.child(icone("jogar", 16., 0xffffff))).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.jogar(None, cx))))
                        .child(self.botao("entrar", "Entrar em…", false).h(px(44.)).px_5().text_size(px(16.)).child(icone("elo", 17., 0xffffff)).on_click(cx.listener(|s, _: &ClickEvent, w, cx| { s.sobre = Sobre::Entrar; s.achados.clear(); let f = s.busca.read(cx).foco.clone(); f.focus(w, cx); cx.notify() }))))
                    .when_some(self.isolamento.clone().filter(|_| self.ajustes.valor("sandbox", "1") == "1"), |d, m| d.child(div().id("isolamento").mt_4().px_3().py_2().rounded(px(10.)).bg(rgb(0x5a3a1c)).text_size(px(13.)).cursor_pointer().hover(|d| d.bg(rgb(0x6b4724))).child(format!("O Roblox vai abrir sem isolamento: {m} Clique para ver como resolver.")).on_click(|_, _, cx| cx.open_url(AJUDA_ISOLAMENTO))))
                    .when_some(self.atualizacao.clone(), |d, v| d.child(div().id("nova").mt_4().px_3().py_2().rounded(px(10.)).bg(rgb(PAINEL)).text_size(px(13.)).cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(match v { _ if self.ocupado => "Atualizando…".to_string(), Novidade::Saiu(v) => format!("A versão {v} saiu. Clique para atualizar."), Novidade::Espera(v) => format!("A versão {v} já foi baixada e entra quando o Roblox fechar."), Novidade::Pronta(v) => format!("Atualizado para a {v}. Clique para reabrir o launcher.") }).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.atualizar(cx))))))
                .child(div().relative().flex_none().size(px(lado)).child(img("logo.svg").size_full()).when_some(self.avatar.clone(), |d, p| d.child(img(p).absolute().left(px(lado * 0.17)).top(px(-lado * 0.06)).size(px(lado * 0.66)).object_fit(ObjectFit::Contain)))))
            .child(div().flex_none().flex().flex_col().rounded_b(r).bg(rgb(PAINEL)).border_t_1().border_color(rgb(0x34343a)).px(px(24.)).pt_3().pb_3().gap_1()
                .child(div().px_2().text_size(px(16.)).font_weight(FontWeight::BOLD).child(if self.tem_recentes { "Voltar a jogar" } else { "Populares agora" }))
                .child(div().id("jogos").flex().gap_1().h(px(174.)).overflow_x_scroll().children(self.jogos.iter().enumerate().map(|(i, j)| self.cartao(i, j, false, cx))).when(self.jogos.is_empty(), |d| d.items_center().justify_center().text_color(rgb(FRACO)).text_size(px(13.)).child(if self.carregando { "Carregando…" } else { "Sem conexão com o Roblox" }))))
    }
    fn configuracoes(&self, cx: &mut Context<Self>) -> Div {
        let par = |v: &[(&str, &str)]| v.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
        let abas = [(Aba::Geral, "Geral"), (Aba::Graficos, "Gráficos e janela"), (Aba::Contas, "Contas"), (Aba::Capturas, "Capturas"), (Aba::Plugins, "Plugins"), (Aba::Ferramentas, "Ferramentas")];
        let g = |v: Vec<AnyElement>| div().flex().flex_col().rounded(px(14.)).overflow_hidden().bg(rgb(PAINEL)).children(v); let t = |s: &'static str| div().pt_3().px_1().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(rgb(FRACO)).child(s);
        let acao = |s: &Self, id: &'static str, nome: &'static str| s.botao(id, nome, false).when(s.ocupado, |d| d.opacity(0.5));
        let corpo = match self.aba {
            Aba::Geral => div().child(t("Jogo")).child(g(vec![self.chave("reconectar", "Voltar ao jogo quando a internet cair", "Só age se a internet deste computador caiu; expulsões não contam.", true, cx), self.chave("avisos", "Avisos do sistema", "Captura salva, gravação pronta, internet caiu ou voltou, link copiado.", true, cx), self.chave("gamemode", "GameMode", "Usa o Feral GameMode, se estiver instalado.", true, cx)]))
                .child(t("Som e voz")).child(g(vec![self.opcoes("saida_som", "Saída do som", "Troca na hora, mesmo com o jogo aberto. Escolha por aqui: a lista do menu do Roblox é fixa e só mostra o padrão.", "auto", self.aparelhos("saida_som", false), cx), self.chave("microfone", "Microfone no chat de voz", "Desligado, o jogo recebe silêncio.", true, cx), self.opcoes("entrada_som", "Microfone", "", "auto", self.aparelhos("entrada_som", true), cx),
                    linha("Testar o microfone", "Clique e fale por um segundo. Nada é guardado nem enviado.").child(acao(self, "mic", if self.ocupado { "Ouvindo…" } else { "Testar" }).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--testar-microfone"], cx)))).into_any_element()]))
                .child(t("Mouse e controle")).child(g(vec![self.chave("mouse_bruto", "Mouse sem aceleração na câmera", "", true, cx), self.chave("vibracao", "Vibração do controle", "Nos jogos que usam vibração.", true, cx), self.chave("movimento", "Inclinar para jogar (experimental)", "Entrega ao jogo o sensor de movimento do notebook que vira tablet ou do controle de PlayStation. Só é lido com isto ligado.", false, cx)]))
                .child(t("Segurança")).child(g(vec![self.chave("sandbox", "Isolar o Roblox do resto do sistema", "Recomendado. Usa o bubblewrap.", true, cx), self.chave("chaveiro", "Guardar a sessão cifrada no chaveiro do sistema", "Usa o KWallet ou o GNOME Keyring. O sistema pode pedir a senha do chaveiro ao abrir o jogo.", false, cx)]))
                .child(t("Launcher")).child(g(vec![self.opcoes("procurar_atualizacao", "Versões novas do camada-android", "Sozinho: baixa e confere ao abrir o launcher, e nunca troca com o Roblox aberto. O programa de antes fica guardado.", "1", par(&[("1", "Atualizar sozinho"), ("avisar", "Só avisar"), ("0", "Não procurar")]), cx)])),
            Aba::Graficos => { let mut gp = par(&[("auto", "Automática")]); gp.extend(self.gpus.iter().filter(|x| x.1 != "processador").map(|x| (x.0.clone(), x.0.clone()))); let mut mo = par(&[("auto", "O do sistema")]); mo.extend(self.monitores.iter().map(|x| (x.0.clone(), format!("{} ({})", x.0, x.1))));
                div().child(t("Imagem")).child(g(vec![self.opcoes("perfil_grafico", "Perfil gráfico", "Aplica as opções de qualidade do próprio Roblox na próxima abertura.", "manual", par(&[("manual", "O do jogo"), ("desempenho", "Desempenho"), ("equilibrado", "Equilibrado"), ("qualidade", "Qualidade")]), cx), self.opcoes("graficos", "Desenhar com", "", "auto", par(&[("auto", "Vulkan"), ("opengl", "OpenGL")]), cx),
                    self.opcoes("apresentacao", "Sincronização", "Mailbox evita rasgos com pouca espera; Imediato responde mais rápido.", "auto", par(&[("auto", "Automática"), ("mailbox", "Mailbox"), ("immediate", "Imediato"), ("fifo", "VSync")]), cx), self.opcoes("gpu", "Placa de vídeo (Vulkan)", "", "auto", gp, cx)]))
                    .child(t("Janela")).child(g(vec![self.chave("tela_cheia", "Abrir em tela cheia", "Alt+Enter ou F11 alternam durante o jogo.", false, cx), self.opcoes("monitor", "Monitor da tela cheia", "", "auto", mo, cx), self.opcoes("escala", "Tamanho da interface", "", "auto", par(&[("auto", "O do sistema"), ("1", "100%"), ("1.25", "125%"), ("1.5", "150%"), ("2", "200%")]), cx)]))
                    .child(t("Desempenho")).child(g(vec![self.opcoes("fps", "Taxa de quadros máxima (FPS)", "Meta experimental ao abrir o jogo. Use F8 para conferir o FPS real.", "240",
                        par(&[("0", "Jogo"), ("30", "30"), ("60", "60"), ("90", "90"), ("120", "120"), ("144", "144"), ("165", "165"), ("180", "180"), ("240", "240 FPS")]), cx),
                        self.opcoes("fps_fundo", "FPS com a janela em segundo plano", "Vale depois de 3 s em outra janela.", "30", par(&[("5", "5"), ("15", "15"), ("30", "30"), ("0", "Não reduzir")]), cx), self.chave("medidor", "Mostrar o medidor ao abrir", "FPS, CPU, GPU, memória e ping. F8 mostra ou esconde; F12 captura a tela; Shift+F12 grava.", false, cx)])) }
            Aba::Contas => div().child(t("Suas contas")).child(g(self.contas.iter().enumerate().map(|(i, c)| { let sub = if c.usuario.is_empty() { "Ainda não entrou".into() } else { format!("@{} · {}", c.usuario, c.perfil) };
                    div().id(SharedString::from(format!("conta-{i}"))).flex().items_center().gap_3().p_3().cursor_pointer().hover(|d| d.bg(rgb(CARTAO))).child(self.retrato(c, 36.)).child(div().flex_1().child(div().font_weight(FontWeight::MEDIUM).child(c.rotulo())).child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child(sub))).when(i == self.atual, |d| d.child(icone("certo", 18., 0x9d9dff))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.escolher(i, cx))).into_any_element() }).collect()))
                .when(!self.conta().usuario.is_empty(), |d| d.child(div().flex().items_center().gap_3().child(self.botao("sair", if self.sair { "Clique de novo para confirmar".to_string() } else { format!("Sair de {}", self.conta().rotulo()) }, false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.sair_da_conta(cx)))).when(self.sair, |d| d.child(div().text_size(px(12.5)).text_color(rgb(FRACO)).child("Você terá de entrar de novo nesta conta."))))).child(t("Adicionar conta")).child(div().flex().items_center().gap_2().child(div().flex().flex_1().px_4().rounded_full().bg(rgb(PAINEL)).child(self.nova.clone())).child(self.botao("criar", "Criar", true).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let t = s.nova.read(cx).texto.clone(); s.criar_conta(&t, cx) }))))
                .child(div().px_1().text_size(px(12.5)).text_color(rgb(FRACO)).child("Cada conta tem sessão e dados próprios, e várias podem ficar abertas ao mesmo tempo.")),
            Aba::Capturas => div().child(t("Suas capturas")).child(if self.capturas.is_empty() { div().p_4().rounded(px(14.)).bg(rgb(PAINEL)).text_size(px(13.5)).text_color(rgb(FRACO)).child("Nenhuma ainda. No jogo, F12 captura a tela e Shift+F12 grava. As fotos que o Roblox salva também aparecem aqui.") } else { div().flex().flex_wrap().p_2().rounded(px(14.)).bg(rgb(PAINEL)).children(self.capturas.iter().enumerate().map(|(i, c)| self.captura(i, c, cx))) })
                .child(div().px_1().text_size(px(12.5)).text_color(rgb(FRACO)).child("Clique para abrir. Para compartilhar, arraste uma delas para o Discord ou para o navegador; se não funcionar no seu ambiente, use Pasta.")).child(div().flex().child(self.botao("pcap", "Abrir a pasta", false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| if let Some(p) = &s.pasta { let _ = std::fs::create_dir_all(p); cx.open_with_system(p) })))),
            Aba::Plugins => div().child(t("Plugins instalados")).child(if self.plugins.is_empty() { div().p_4().rounded(px(14.)).bg(rgb(PAINEL)).text_size(px(13.5)).text_color(rgb(FRACO)).child(format!("Nenhum. Coloque a pasta do plugin em {}", dados::base().join("plugins").display())) } else { g(self.plugins.iter().map(|(n, p, on)| { let (n, on) = (n.clone(), *on); linha(n.clone(), p.clone()).child(self.botao(format!("pl-{n}"), if on { "Desativar" } else { "Permitir e ativar" }, !on).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| { let a = format!("--plugin-{}={n}", if on { "desativar" } else { "ativar" });
                    let t = cx.background_executor().spawn(async move { dados::pedir(&[&a]) }); cx.spawn(async move |eu, cx| { let r = t.await; let _ = eu.update(cx, |s, cx| { if let Err(e) = r { s.avisar(e, cx) } s.ler_plugins(cx) }); }).detach() }))).into_any_element() }).collect()) }),
            Aba::Ferramentas => div().child(t("Trazer ajustes de outro programa")).child(g(vec![linha("Sober", "Só preferências: contas e fflags não são copiadas.").child(acao(self, "sober", "Importar").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--importar=sober"], cx)))).into_any_element(), linha("Cordial", "Só preferências.").child(acao(self, "cordial", "Importar").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--importar=cordial"], cx)))).into_any_element()]))
                .child(t("Integrações")).child(g(vec![linha("Steam", "Cria um atalho na sua biblioteca. Feche a Steam antes.").child(acao(self, "steam", "Adicionar").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--steam"], cx)))).into_any_element()]))
                .child(t("Versões")).child(g(vec![linha("camada-android", concat!("Versão ", env!("CARGO_PKG_VERSION"))).child(acao(self, "versao", "Procurar atualização").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.procurar_versao(cx)))).into_any_element(), linha("Roblox", self.roblox.clone().unwrap_or("ainda não instalado".into())).child(acao(self, "rbx", "Atualizar").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--instalar"], cx)))).child(acao(self, "rbxv", "Voltar versão").on_click(cx.listener(|s, _: &ClickEvent, _, cx| s.tarefa(&["--voltar-versao"], cx)))).into_any_element()]))
                .child(t("Pastas")).child(div().flex().gap_2().child(self.botao("pdados", "Abrir a pasta de dados", false).on_click(|_, _, cx| { let b = dados::base(); let _ = std::fs::create_dir_all(&b); cx.open_with_system(&b) })).child(self.botao("prel", "Falhas registradas", false).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let p = s.conta().pasta().join("falhas"); if p.is_dir() { cx.open_with_system(&p) } else { s.avisar("Nenhuma falha registrada nesta conta.", cx) } })))),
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
            Sobre::Contas => caixa().top(px(48.)).left(px(10.)).w(px(260.)).on_mouse_down_out(fecha).children(self.contas.iter().enumerate().map(|(i, c)| item(format!("c{i}").into()).child(self.retrato(c, 28.)).child(div().flex_1().min_w_0().child(div().truncate().child(c.rotulo())).when(!c.usuario.is_empty(), |d| d.child(div().truncate().text_size(px(12.)).text_color(rgb(FRACO)).child(format!("@{}", c.usuario))))).when(i == self.atual, |d| d.child(icone("certo", 16., 0x9d9dff))).on_click(cx.listener(move |s, _: &ClickEvent, _, cx| s.escolher(i, cx))))).child(item("cm".into()).child(icone("mais", 18., 0xe8e8ee)).child("Adicionar conta").on_click(vai(Aba::Contas))).into_any_element(),
            Sobre::Menu => caixa().top(px(48.)).right(px(10.)).w(px(230.)).on_mouse_down_out(fecha).children([(Aba::Geral, "Ajustes"), (Aba::Graficos, "Gráficos e janela"), (Aba::Contas, "Contas"), (Aba::Capturas, "Capturas"), (Aba::Plugins, "Plugins"), (Aba::Ferramentas, "Ferramentas")].map(|(a, n)| item(format!("m-{n}").into()).child(n).on_click(vai(a)))).into_any_element(),
            Sobre::Entrar => div().occlude().absolute().inset_0().bg(rgba(0x000000a0)).flex().justify_center().items_start().pt(px(70.)).child(div().w(px(700.)).max_w_full().mx_4().p_4().rounded(px(18.)).bg(rgb(0x2b2b30)).border_1().border_color(rgb(0x45454d)).shadow_lg().flex().flex_col().gap_3().on_mouse_down_out(fecha)
                .child(div().flex().items_center().gap_3().px_4().rounded_full().bg(rgb(CARTAO)).child(icone("busca", 18., FRACO)).child(self.busca.clone()).child(self.botao("ir", "Ir", true).h(px(30.)).on_click(cx.listener(|s, _: &ClickEvent, _, cx| { let t = s.busca.read(cx).texto.clone(); s.procurar(t, cx) }))))
                .when(self.buscando, |d| d.child(div().p_4().text_color(rgb(FRACO)).child("Procurando…"))).when(!self.achados.is_empty(), |d| d.child(div().id("achados").flex().flex_wrap().max_h(px(370.)).overflow_y_scroll().children(self.achados.iter().enumerate().map(|(i, j)| self.cartao(i, j, true, cx)))))).into_any_element() })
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
    match a.next().as_deref() { Some("--versao") => { println!("camada-launcher {}", env!("CARGO_PKG_VERSION")); return } // links e opções são com o motor: o launcher sai do caminho
        Some(_) => { use std::os::unix::process::CommandExt; eprintln!("erro: {}", Command::new(dados::motor()).args(std::env::args_os().skip(1)).exec()); std::process::exit(1) } None => {} }
    gpui_platform::application().with_assets(Arte).run(|cx: &mut App| {
        let b = Bounds::centered(None, size(px(980.), px(680.)), cx);
        let r = cx.open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(b)), titlebar: Some(gpui::TitlebarOptions { title: Some("camada-android".into()), ..Default::default() }), app_id: Some(std::env::var("FLATPAK_ID").unwrap_or("camada-android".into())), window_min_size: Some(size(px(760.), px(540.))), window_background: WindowBackgroundAppearance::Transparent, window_decorations: Some(WindowDecorations::Client), ..Default::default() }, |w, cx| cx.new(|cx| Launcher::novo(w, cx)));
        cx.spawn(async move |cx| { let r = r.await; cx.update(|cx| match r { Ok(_) => cx.activate(true), Err(e) => { eprintln!("erro: não consegui abrir a janela: {e}"); cx.quit() } }) }).detach();
    });
}
use std::process::Command;
