//! Os grupos da faixa lado a lado, sem rolagem: o que não cabe na largura vira um botão com o nome dele e uma
//! setinha, que abre o grupo por baixo da faixa (como no PowerPoint, no FeatherSlide e no FeatherCAD).

use std::cell::RefCell;

use feather_ui::icones::{icone, icone_traco};
use feather_ui::tema::*;
use pelicano::column;
use pelicano::*;

use crate::idioma::tr;
use crate::{inserir, Msg};

pub struct Grupo<'a> {
    pub inteiro: Element<'a, Msg>,
    pub nome: &'static str,
}

thread_local! {
    /// Onde cada grupo ficou no último desenho, para abrir o recolhido embaixo do botão dele.
    static LUGARES: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
}

fn icone_do_grupo(nome: &str) -> &'static str {
    match nome {
        "Ferramentas" | "Ferramenta" => "pointer",
        "Anotações" | "Anotar" => "highlight",
        "Páginas" | "Ordem" => "files",
        "Zoom" => "zoom-in",
        "Exibição" | "Disposição" => "book-2",
        "Seleção" | "Campos" => "checks",
        "Documento" | "Inserir" | "Criar" => "file-plus",
        "Formato" | "Tarja definitiva" => "crop",
        "Lote e leitura" | "Dados" => "list-details",
        "Estilo" => "pencil",
        "Formas e anexos" => "shapes",
        "Imagem" => "photo-effects",
        "Texto" => "text-size",
        "Alinhar" | "Escala" | "Medir" => "arrows-horizontal",
        "Encaixe" | "Otimizar" => "arrows-maximize",
        "Guias" => "arrows-vertical",
        "Comentários" | "Revisão" => "message-2",
        "Validar e calcular" => "math-function",
        "Assinaturas" => "signature",
        "Proteger" => "lock",
        "Exportar" => "device-floppy",
        "Painéis" => "layout-sidebar",
        "Janela" => "maximize",
        _ => "file-text",
    }
}

fn recolhido<'a>(i: usize, nome: &'static str) -> Element<'a, Msg> {
    let rotulo = row![text(tr(nome)).size(12).no_wrap(), icone_traco("chevron-down", 12.)].spacing(4).align(Align::Center);
    let abrir = button(column![icone(icone_do_grupo(nome), 24.), rotulo].spacing(7).align(Align::Center)).padding([10u16, 8])
        .style(|t, s| estilo_botao_grande(false)(t, s).border(Border::rounded(9.0))).on_press(Msg::GrupoAbrir(Some(i)));
    container(abrir).height(Length::FILL).align_y(Align::Center).padding([0u16, 2]).into()
}

struct Encaixe<'a> {
    /// (inteiro, recolhido)
    grupos: Vec<(Element<'a, Msg>, Element<'a, Msg>)>,
    recolhidos: RefCell<Vec<bool>>,
}

pub fn encaixar(grupos: Vec<Grupo<'_>>) -> Element<'_, Msg> {
    let grupos = grupos.into_iter().enumerate().map(|(i, g)| (g.inteiro, recolhido(i, g.nome))).collect();
    Element::new(Encaixe { grupos, recolhidos: RefCell::default() })
}

impl Encaixe<'_> {
    fn a_vista(&self) -> Vec<&dyn Widget<Msg>> {
        self.grupos.iter().zip(&*self.recolhidos.borrow()).map(|((i, r), recolhido)| if *recolhido { r.widget() } else { i.widget() }).collect()
    }
}

impl Widget<Msg> for Encaixe<'_> {
    fn size(&self) -> (Length, Length) { (Length::FILL, Length::FILL) }
    fn layout(&self, cx: &mut LayoutCx, l: Limits) -> Node {
        let livre = Limits::new(Size::new(f32::INFINITY, l.max.height));
        let mut nos: Vec<Node> = self.grupos.iter().enumerate().map(|(i, g)| cx.child(i * 2, &g.0, livre)).collect();
        let mut recolhidos = vec![false; nos.len()];
        let mut largura = nos.iter().map(|n| n.size().width).sum::<f32>();
        for i in (0..nos.len()).rev() {
            if largura <= l.max.width { break; }
            let no = cx.child(i * 2 + 1, &self.grupos[i].1, livre);
            let ganho = nos[i].size().width - no.size().width;
            // Grupo de um botão só não ganha nada recolhido.
            if ganho > 0.0 {
                largura -= ganho;
                nos[i] = no;
                recolhidos[i] = true;
            }
        }
        // Recolher um grupo largo pode sobrar lugar: volta a abrir, da esquerda, o que ainda couber.
        for i in 0..nos.len() {
            if recolhidos[i] {
                let no = cx.child(i * 2, &self.grupos[i].0, livre);
                let falta = no.size().width - nos[i].size().width;
                if largura + falta <= l.max.width {
                    largura += falta;
                    nos[i] = no;
                    recolhidos[i] = false;
                }
            }
        }
        let mut x = 0.0;
        for n in &mut nos {
            n.place(Point::new(x, 0.0));
            x += n.size().width;
        }
        *self.recolhidos.borrow_mut() = recolhidos;
        Node { rect: Rect::new(Point::ORIGIN, l.max), key: cx.key(), children: nos, ..Default::default() }
    }
    fn draw(&self, n: &Node, cx: &mut DrawCx) {
        LUGARES.with(|l| *l.borrow_mut() = n.children.iter().map(|c| c.rect).collect());
        for (w, no) in self.a_vista().into_iter().zip(&n.children) { w.draw(no, cx); }
    }
    fn event(&self, n: &Node, ev: &Event, cx: &mut EventCx<Msg>) -> Captured {
        if self.a_vista().into_iter().zip(&n.children).any(|(w, no)| w.event(no, ev, cx) == Captured::Yes) { Captured::Yes } else { Captured::No }
    }
}

/// O grupo recolhido `i` aberto por cima da tela, embaixo do botão dele. Clicar fora fecha.
pub fn aberto(grupo: Grupo<'_>, i: usize, altura: f32) -> Element<'_, Msg> {
    let lugar = LUGARES.with(|l| l.borrow().get(i).copied()).unwrap_or(Rect::new(Point::ORIGIN, Size::new(0.0, 0.0)));
    let largura = match inserir::janela().0 { 0.0 => 1280.0, l => l };
    let caixa = container(grupo.inteiro.map(|m| Msg::DoGrupo(Box::new(m)))).height(altura)
        .style(|_| Style::default().background(COR_PAINEL()).border(Border::rounded(9.0).color(COR_BORDA(), 1.0))
            .shadow(Shadow { color: COR_SOMBRA(), offset: Point::new(0.0, 4.0), blur: 12.0 }));
    // Na metade direita alinha pela direita do botão, para não sair da janela.
    let direita = lugar.x + lugar.width / 2.0 > largura / 2.0;
    let (left, right) = if direita { (0.0, (largura - lugar.x - lugar.width).max(8.0)) } else { (lugar.x.max(8.0), 0.0) };
    stack![
        mouse_area(Space::new(Length::FILL, Length::FILL)).on_press(Msg::GrupoAbrir(None)),
        container(opaque(caixa)).width(Length::FILL).align_x(if direita { Align::End } else { Align::Start })
            .padding(Padding { top: lugar.y + lugar.height + 4.0, left, right, bottom: 0.0 }),
    ].into()
}

/// Ajustes que se repetem (zoom, digitação, menu suspenso): o grupo fica aberto para o próximo clique.
pub fn fica_aberto(m: &Msg) -> bool {
    matches!(m, Msg::Suspenso(_) | Msg::CampoZoom(_) | Msg::ZoomMais | Msg::ZoomMenos)
}
