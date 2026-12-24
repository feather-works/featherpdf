# Pendências do FeatherPDF

## Para o "New in" da próxima versão

(entra no README na próxima versão; terminar com o aviso de contato@maragon.dev)

- **Send feedback:** *Menu ▸ Send feedback…* (also in *Settings ▸ About*) opens an email or GitHub draft for you to check and send; nothing is sent by itself, and the open PDF never goes along. The app asks once, on the tenth start without a file.
- **Password-protected PDFs from the start page:** the password box now shows up; before, opening one with no other document open showed nothing.
- **Automatic recovery:** the copy is only made again when something changed, instead of cloning and writing the whole document every minute.
- The Menu scrolls in a short window instead of cutting off its last items.
- The window can be resized by its edges on the home page too, not only with a document open.
- **Comments panel:** every button is visible again (no large gap, no scroll bar over Reply), and documents with thousands of comments no longer slow the window down (100 at a time, with "Show more").
- **Dates in your time zone:** comments, document properties, file versions and digital signatures now show the time of your computer instead of UTC.
- **Ribbon without a scroll bar:** in a narrow window, the groups that don't fit become a button with ▾ that opens them right below; the tabs that don't fit go under *More*, and the status bar and the Redact panel fit too.
- **Dialogs on small screens:** the buttons of Properties, Compress, Passwords and the others always stay visible; the content scrolls.
- **Search ignores accents** in recent files, commands, tools and comments: "relatorio" finds "Relatório.pdf".
- **Bookmarks panel in large PDFs:** with more than 300 bookmarks, the panel no longer slows the whole window down; each one takes a single line, with the full title in the tooltip.

## Rodada de 22/12/2026 (desempenho)

- **Painéis conferidos por imagem** (`fotografar_paineis`, os 24 na largura de fábrica): a barra de rolagem não cobre mais campos e
  cartões (Marcas, Regras, Comentários), título comprido quebra linha em vez de empurrar o X, e a lista vazia da Tarja ganhou margem.
  Só o estado vazio da maioria foi visto; faltam os painéis cheios e a largura mínima.
- **Botões dos diálogos em janela baixa:** os nove passam a altura da janela (`inserir::altura`) e o corpo rola. Teste
  `os_botoes_dos_dialogos_cabem_na_janela_minima` (760×480).
- **Data no fuso do computador:** as três leituras de data ignoravam o fuso escrito no PDF; comentário saía 3 h adiantado e a
  assinatura das 21h30 aparecia no dia seguinte. Agora todas passam por `propriedades::data_no_fuso`; a gravação já era certa (UTC).
- **Painel Comentários:** as fileiras de botões quebram linha (`wrap`) em vez de rolar para o lado: a rolagem deixava um vão de meia
  tela sob os filtros e cobria "Responder"; o mesmo nos campos de Cabeçalho e rodapé. A lista monta 100 comentários por vez
  (`revisao::LOTE`, "Mostrar mais"). `medir_comentarios`, 2000 comentários e 1000 respostas: 150 → 26 ms por quadro. Fica: as
  anotações são relidas a cada quadro (7 ms). Teste `painel_de_comentarios_mostra_em_lotes`.
- **Bordas na página inicial:** `tela::alcas` agora entra também sem documento aberto. Teste `a_pagina_inicial_redimensiona_pelas_bordas`.
- **Buscas sem acento** (`feather_ui::ajuda::normalizar`): recentes, pesquisa de comandos, ferramentas e filtro de comentários; "relatorio"
  acha "Relatório.pdf". Teste `comando_se_acha_sem_acento`.
- **Marcadores:** acima de 300 (`MARCADORES_INTEIROS`) a lista só monta os que estão à vista (`virtual_list`, altura fixa, título com
  reticências e inteiro na dica); até 300, título comprido continua quebrando linha. Medido com `medir_paineis` (1000 páginas, 2000
  marcadores, janela 1400×850): 90 → 20 ms por quadro. Sem painel 16, miniaturas 22 e organizador 22 ms: ficam como estão.

## Rodada de 21/12/2026 (desempenho, usabilidade, opinião)

- **Enviar opinião…** (`opiniao.rs`, diálogo comum `feather_ui::opiniao`): por cima de tudo, também na página inicial; as teclas
  não chegam ao documento de trás. `aberturas` no `config.txt` conta só a abertura limpa (sem arquivo, sem abas nem cópias
  voltando), então a pergunta da décima não é perdida; quem só abre por dois cliques num PDF não é perguntado. Fica aberto depois
  de Enviar: o `xdg-open` não diz se havia programa de e-mail.
- **Senha na página inicial:** `tela::janela` devolvia a página inicial antes de montar os diálogos, e o pedido de senha ficava
  invisível sem documento aberto. Teste `pedido_de_senha_aparece_na_pagina_inicial` (falha no código de antes).
- **Cópia de recuperação só quando mudou** (`App::copiado`: rodada das edições + documentos). Medido com `medir_recuperacao`
  (300 páginas, 30 linhas e uma foto em cada; perfil de teste): cada minuto parado custava
  15–20 ms na janela, 46–62 ms em fundo e 4 MB gravados; agora, zero nos três (a cópia sai só no minuto seguinte a uma mudança).
- **Texto longo da opinião (auditoria de 21/12, corrigido):** a caixa não é mais cortada; só o rascunho, com aviso para usar *Copiar texto*
  (feather-ui `cca17a1`).

## Auditoria de 14/12 (código do dia), corrigido com teste

- PDF/A: bloco do XMP antigo só fica se declarar ele mesmo os prefixos que usa e não usar dc/xmp/pdf/pdfaid (prefixo
  declarado só na raiz deixava XML inválido e dc:title repetido).
- Destinos: ao gravar na árvore /Names (tarja, criar, trocar, apagar), link com /Dest em nome PDF vira texto (leitor estrito o perdia).
- Comentário novo e de outro programa usam o mesmo desenho (`aparencia_pelo_tipo`); seta (/LE) de outro programa ganha ponta;
  ícone da nota encolhe em /Rect pequeno; retângulo e elipse com o traço por dentro do /Rect.
- Botão de opção sem /AP nem /AS ganha um estado por botão (com "Yes" em todos, o /V ligava o grupo inteiro).

## Intensivão rumo à 1.0 — 01/12/2026 (recursos; congelamento em 08/12)

Meta combinada: FeatherPDF 1.0 até 14/12. Recursos até 07/12; de 08 a 10/12 auditoria e correções; 11–12/12
testes no app de verdade (um app por vez) e medição; 13/12 gerar da tag; 14/12 folga.

Feito em 01/12 (17 commits, de `fa48f90` a `67a5cc6`; paridade de 327 ✅ / 72 🟡 para 350 ✅ / 60 🟡):
- Acessibilidade: Criar tags (/P e /Figure na ordem do conteúdo), idioma, título na janela, Tab pela estrutura,
  texto alternativo das figuras e descrição dos campos um por um, links descritos pelo destino, Salvar relatório.
- Texto: Itálico e Sublinhado no texto novo; Linhas mais separadas/juntas; Ctrl+C na linha escolhida copia o texto.
- Imagem: Ctrl+C na imagem escolhida copia os pixels originais; imagem sem /Filter agora é lida (Exportar ▸ Fotos e recompressão a pulavam).
- Comentários: cor (5) e espessura do desenho depois de feito; Inserir (sinal ^ sem riscar).
- Propriedades mostram o XMP e avisam divergência; Novo da área de transferência; cor da tarja;
  anexo PDF abre numa aba; Remover marca d'água; Máscara livre em campo; Rubricar todas as páginas.

Feito em 04/12 (loop): Preencher e assinar ▸ **Marcas rápidas** ✓ ✗ • e Data (de hoje, no fuso do computador): a ferramenta
fica ativa para marcar várias caixas, a marca sai centrada no clique. Entra no "New in" do README da 1.0. Limites: ✓ e ✗ precisam
de uma fonte do computador com eles (sem nenhuma, aparece o erro e nada entra); a data é dd/mm/aaaa também em inglês.
✅ (04/12) `featherpdf_core::hoje()` agora é no fuso do computador (chrono, que já vinha no lock): `{data}` de cabeçalho/rodapé,
fluxos em lote, carimbo, marca Data e o "hoje" do calendário dos campos. A data gravada no PDF (/M, D:…Z) segue em UTC, certa.
✅ O ano padrão de campo de data (`formularios.rs`) também é local agora.
Feito em 04/12 (loop): **Ctrl+G** escolhe o número da página na barra de baixo (digitar troca, Enter vai); na Ajuda (F1).
✅ (15/12) Na leitura e na apresentação (sem a barra) o Ctrl+G abre o campo da página num cartão no canto; Esc fecha só o campo.
Feito em 04/12 (loop): **Alt+←** volta à página de antes do último salto (link, marcador, busca, Ctrl+G, miniatura;
a página vizinha não conta), por aba, até 50; página excluída depois do salto é pulada. Limite: vai pelo número da página
(depois de reordenar, volta para o mesmo número). **Alt+→** (04/12) vai de novo para onde o Alt+← voltou; um salto novo apaga esse caminho. Conferir no app se o sistema não fica com o Alt+←.
Feito em 04/12 (loop): erro de imagem (Ctrl+C, Inserir ▸ Imagem, assinatura de arquivo e guardada) sai numa frase clara
(formato não lido, grande demais, arquivo ilegível, estragada) em vez do texto em inglês do crate `image` (`inserir::erro_imagem`).
Feito em 04/12 (loop): **Página a página** (Exibir e barra de baixo): só a página atual na tela; trocar de disposição fica
na mesma página. Com a página inteira à vista, a roda troca de página (um clique = uma; touchpad soma). ✅ (15/12) Página maior que a tela: a roda rola dentro dela e troca de página na beira (subindo, a anterior aparece pelo fim; com teste). Fora do grupo da Página Inicial
(4 itens empurravam "Leitura" por cima do rótulo). Ícone `file-text` (o `file` é o desenho colorido de quebra de página).
Feito em 04/12 (loop): Páginas ▸ **Inverter a ordem** (escolhidas trocam entre si; sem escolha, o documento todo), core
`inverter_ordem`. Feito em 04/12 (loop): Páginas ▸ **Escolher em branco** desenha cada página a 50% e escolhe as com tinta < 0,01% (sem 5% de
borda), também escaneadas em branco; a pessoa confere e tecla Delete. O `pagina_em_branco` do core (usado nos Fluxos) só vê
conteúdo: escaneado em branco passa por ele. Fluxos ▸ Tirar páginas em branco
continua só pelo conteúdo (desfeito no mesmo dia, revisão independente): pelos pixels, lápis claro, cupom desbotado ou caneta
clara contam como sem tinta, e no fluxo ninguém confere. **Decidir com escaneados reais (11–12/12)** se o fluxo passa a usar os
pixels, com que limite. Limites: limite baixo de propósito ("Recebido em" a 11 pt = 0,03%), então escaneado
sujo pode não ser escolhido; conferir com escaneados reais em 11–12/12; num livro grande leva alguns segundos, sem barra.
Revisão independente de 04/12 (os 10 commits do loop), corrigida: página a página não desenhava a página nova na busca, na
troca de aba e ao reabrir onde parou (`rolar_para` agora pede o desenho); Alt+← perdia o histórico na troca de aba e não voltava
de busca com Enter/F3 (a busca passa pelo IrPagina); fluxo de brancas desfeito (acima).
Feito em 04/12 (loop): Exibir ▸ **Duas com capa** (a página 1 sozinha, depois 2-3, 4-5: livro e revista abertos). Os três modos
de duas/uma página viraram botões pequenos empilhados na faixa Exibir (com um grande a mais, "Tela cheia" saía da faixa).
Feito em 04/12 (loop): **Ctrl+Shift+T** reabre o documento da última aba fechada (só os salvos em arquivo; lista só na memória,
até 20; arquivo sumido é pulado); na Ajuda (F1). Menu ▸ **Abrir a pasta do arquivo** (04/12). **Ctrl+Shift+Tab** vai para a aba anterior (04/12). Do brainstorm com o ChatGPT (04/12, 2ª rodada), tudo feito: menu da página ▸ **Copiar a página N como imagem** (a nitidez do Copiar área, até ~16 MP); imprimir só a atual já existia (Imprimir ▸ Atual).
Feito em 04/12 (loop): **Alt+↓ / Alt+↑** vai à próxima/anterior página com comentário, sem abrir o painel (na Ajuda).
Brainstorm de revisão com o ChatGPT (04/12, 3ª rodada): buscar nos comentários já existe (filtro do painel lê texto e
respostas); realçar todas as ocorrências já existe (amarelo, a atual mais forte). Feito: botão copiar no cartão do comentário
(no realce, o trecho marcado). Fica: ocultar comentários com um clique (o `render_annotations` do hayro-interpret esconde também
os campos de formulário; filtrar por tipo pede vendorizar o hayro-interpret).
Revisão independente de 07/12 (abas e .otf), corrigida: as abas voltavam na ordem em que terminavam de carregar e a da frente
se perdia (agora uma por vez, a da frente marcada com "* " no abas.txt; erro ou senha não travam a fila, com teste); a lista sai
também ao abrir com arquivo (uma queda depois não traz a lista velha); os testes não tocam no abas.txt real; a .otf precisa de
ç/ã/é com o nome padrão (com "uni00E7" os acentos sairiam em branco); .otf com contorno TrueType entra na lista. Ficam:
- ✅ (07/12, tarde) Dois PDFs com senha na lista: o segundo sumia (`pedido_senha` guarda um só). Agora o com senha segura a fila até a
  janela fechar: abriu, segue; senha errada pergunta de novo; Cancelar pula o arquivo (com teste).
- ✅ (07/12, noite) Duas instâncias abertas sem arquivo: a que fechava por último gravava/apagava o abas.txt da outra (e, com o
  tique de 60 s, a segunda reabriria os PDFs da primeira). Agora `escutar` vê se a porta do instancia.txt ainda atende antes de
  gravar a sua; se sim, esta janela não lê nem grava a lista (`instancia::outra_aberta`). Limite no código (`shortcut:`). Não
  testado com duas janelas de verdade (um app por vez): conferir em 11–12/12. (A revisão dizia que o
  `recuperacao::apagar_tudo()` apagava as cópias da outra instância viva: conferido, não apaga; só a pasta própria e as
  recolhidas de execuções que caíram, e a pasta viva fica presa pelo `try_lock`.)
  Revisão independente de 07/12, noite, corrigida: a segunda janela gravava a porta dela por cima e, ao fechar, apagava o
  instancia.txt, e uma terceira reabria as abas da primeira; agora a segunda não escuta (o duplo clique vai para a primeira).
  ✅ Porta velha reaproveitada por outro programa fazia a única janela se achar a segunda: agora ela confere com a senha
  (`instancia::responde`, caminho vazio, com teste). Fica: duas janelas abertas no mesmo instante não se veem.
  Na mesma revisão (Ctrl+C na imagem): o resultado é idêntico ao de antes; a cópia agora segue só o /ColorSpace da imagem
  (/Alternates, /AF ou chave estranha podiam levar fluxos grandes, ou o documento inteiro, para a thread da janela).
- ✅ (07/12, tarde) Desligar o computador com o app aberto (SIGTERM, sem CloseRequested) não gravava a lista: agora ela é gravada
  também a cada minuto, se mudou (`Msg::GuardarAbas`, só com a opção ligada e depois de reabrir tudo). Efeito: depois de uma
  queda a lista volta junto com as cópias de recuperação; a cópia de um arquivo salvo e o arquivo ficam em abas separadas.
Revisão independente de 07/12, tarde (fila da senha, abas a cada minuto, rolar até o /XYZ), corrigida com teste: Enter com a senha
vazia sumia com a caixa sem Abrir nem Cancelar e a fila travava (`take_if`); fechar com a senha da fila na tela perdia da lista o
arquivo e os que faltavam (agora `lista_de_abas` junta os pendentes e o tique de 60 s roda também no meio); outro PDF com senha
trocava o pedido da fila (agora avisa "Digite antes a senha de…") e um erro de outro arquivo andava a fila; destino abaixo da página
rolava para a seguinte (limite no pé); página a página também rola até o ponto. ✅ Destino nomeado (link "arquivo.pdf#nome" e a lista do painel) também rola até
o ponto (`DestinoNomeado::topo`).
Captura sem janela de 07/12 (pelicano 0.1.36 e o `widget::Stack` explícito): tela principal, Página Inicial, Editar e
Comentar iguais às de antes, nada sumido nem deslocado. A lista "Fonte…" segue na borda direita da faixa Editar (já anotado em
01/12: a faixa passa de 1672 px e rola). Menu suspenso aberto (largura nova) e Configurações não saem na captura: conferir no app.
Feito em 07/12: **fontes OpenType (.otf)** na lista Fonte da faixa Editar e na troca de fonte (negrito/itálico, voltar à família,
PDF/A): a tabela `CFF ` vai como `FontFile3 /Type1C` numa fonte /Type1 WinAnsi (letras achadas pelo nome do glifo). Nesta máquina eram
91 de 355 famílias fora da lista. Ficam de fora (`programa_cff`): TTC (coleções, como Noto CJK), CFF2 (variáveis, como Cantarell) e CFF
por CID (chinês/japonês). Conferido no poppler (Type 1C embutida, desenho certo) e no hayro (teste). pelicano 0.1.34 → 0.1.36 (menu
suspenso cresce até o nome mais longo, até 360 px; barra arrastável). A 0.1.35 exporta na raiz um `Stack` de empilhamento de pixel que
esconde o `widget::Stack` de camadas: cada arquivo que usa importa `pelicano::widget::Stack`. Os outros apps vão bater nisso ao atualizar.
Feito em 07/12 (loop): Configurações ▸ Documentos ▸ **Reabrir as abas** (desligado por padrão, por privacidade): ao fechar a janela
grava os arquivos das abas em `abas.txt` (pasta de config); abrir sem arquivo reabre os que ainda existem e apaga a lista (depois
de uma queda ela não volta junto com as cópias de recuperação). Documento nunca salvo fica de fora. Limite (`shortcut:`): caminho
com quebra de linha não volta. **Conferir no app em 11–12/12**: o teste de tela foi interrompido (o usuário usava o computador);
só os testes de unidade e a conta das traduções passaram. Também: a página onde parou já volta pelos recentes.

Auditoria de 08/12 (três revisões independentes: salvar, tarja/sanitizar, assinatura/senha), corrigido com teste:
- Embutir fontes não marcava o documento como alterado (Ctrl+S "Nada para salvar", fechar sem perguntar): o `editar` marca sempre.
- Extrair páginas, cópia para a web, cópia protegida/comprimida, Exportar e o resumo dos comentários recusam um arquivo aberto numa aba.
- PDF/A de documento aberto com senha saía sem senha (o lopdf tira o /Encrypt do trailer ao abrir): agora impede.
- Fluxos em lote tiravam as restrições de um PDF só com restrições (`bytes_para_gravar`).
- Helvetica/Arial/Times/Courier sem /Widths usam as larguras reais (`metricas14.rs`, das AFM do hayro): a tarja marcada à mão
  sobre boleto/extrato do FPDF não apagava nada, e seleção/objetos saíam deslocados.
- Sanitizar ▸ Camadas ocultas: imagem/grupo inteiro numa camada oculta vira grupo vazio; o que fica (conteúdo dentro de grupo,
  anotação, página ilegível) é avisado em vez de "já estava limpo".
- "Tirar a senha" e "Proteger e salvar cópia" num arquivo com restrições pedem a senha do dono (decidido pelo usuário em 08/12;
  `dono_libera`): campo na janela Senha e permissões, só quando o arquivo não foi aberto com ela. **Conferir no app em 11–12/12.**
  Fica: as outras saídas (exportar texto/imagens, imprimir) não seguem as permissões do arquivo.
Ficam (achados das revisões, não corrigidos):
- ✅ Busca/Achar CPF olha dentro de Form XObjects (timbre, carimbo, página importada; grupos dentro de grupos até 8 níveis): o
  achado vale pela caixa do grupo inteiro, que a tarja tira inteiro (página importada como grupo fica toda preta: a pessoa
  desmarca na lista). Fica: letras posicionadas uma a uma com Tm não viram linha na página.
- ✅ Tarja: o texto tarjado sai do Info inteiro (Autor, Criador, chaves próprias), do autor e do texto dos comentários e dos títulos,
  sem diferenciar maiúsculas. ✅ (14/12) Também do prefixo dos rótulos de página e do nome dos destinos nomeados (links,
  marcadores e ações GoTo que usam o nome são renomeados junto; GoToR fica). ✅ (14/12) Também do nome (/T) e da dica (/TU) dos campos; nome que ficaria igual ao de um irmão ganha um número.
  ✅ Seleção → tarja usa as caixas reais das letras (`caixas_dos_trechos`; antes, largura igual por letra deixava letra larga de fora).
  ✅ ActualText em tag cujo /Pg só está no pai (herdado) agora sai. Caminho vetorial só sai com ≥25% sob a caixa.
- ✅ Senha digitada (certificado, abrir, Proteger) não vai mais ao console F12. Fica: validação da assinatura só lê a última revisão.
- ✅ Ctrl+S confere a data do arquivo (guardada ao abrir e ao salvar): mudado por outro programa ou janela, não grava por cima,
  avisa e pede outro nome. Limite: em FAT/exFAT a data tem 2 s; mudança de fora dentro desse tempo passa. ✅ (14/12) Os fluxos em lote recusam gravar por cima de um
  arquivo aberto numa aba, também nas partes do Dividir (conferidas todas antes de gravar a primeira).
- ✅ PDF só com restrições tem cópia de recuperação (cifrada como o original, volta com as restrições). Fica: com senha de abrir,
  continua sem cópia (perda total numa queda); fazer exige pedir a senha no meio da recuperação. (Revisto em 14/12: reabrir pela fila
  da senha deixaria a origem na pasta de recuperação; precisa de um caminho próprio e teste na tela.)

Auditoria de 08/12, segunda rodada (páginas e formulários), corrigido com teste:
- Achatar perdia sem aviso campo de texto/lista só com o /V (pypdf, pdftk, sites): agora desenha antes; sem como desenhar, recusa.
  Com /NeedAppearances refaz o desenho dos campos com valor. ✅ (14/12) Caixa de marcar/opção sem /AP ganha a marca ao marcar e ao achatar (o estado ligado vem do /AS ou /V, "On" do pypdf).
- Caixas de marcar com o mesmo nome e valores diferentes (M/F): marcar uma marcava as duas.
- Preencher tira o XFA (cópia em XML do LiveCycle) que mostrava no Acrobat os valores velhos.
- Importar dados de CSV do Excel em português (Windows-1252) estragava os acentos e recusava tudo (`texto_de_planilha`).
Ficam (achados da revisão, não corrigidos):
- ✅ (14/12) Mover/inverter/excluir/duplicar/inserir páginas tira o XFA (o Acrobat usa o AcroForm, que segue as páginas). Girar mantém.
- ✅ Juntar duas cópias de formulário com conta: a conta feita no FeatherPDF passa a usar os nomes novos ("Total 2" soma "Preço 2").
  Fica: conta escrita só em JavaScript por outro programa (sem a nossa marca) continua com os nomes velhos.
- ✅ A aparência do campo segue /MK /R (giro, com /Matrix), /Q (centralizado, à direita) e comb (uma letra por caixinha).
  **Conferir no app em 11–12/12** um formulário do Acrobat em página girada.
- ✅ Juntar leva as camadas (/OCProperties: lista, desligadas, ordem do painel) e do formulário que entra /DR (fontes que faltam),
  /DA (nos campos sem o próprio), /NeedAppearances, /CO e /SigFlags. ✅ Juntar e duplicar tiram o /StructParents das páginas que chegam e das cópias (ficam sem tags, em vez de com as de outra página).
- ✅ XFDF exportado grava o valor de exportação da lista ("BR"), não o texto mostrado ("Brasil").

Auditoria de 08/12, terceira rodada (compressão e exportação), corrigido com teste:
- PDF/A redesenha os campos que pediam (/NeedAppearances; valor preenchido saía vazio) e tira anotações e campos escondidos
  (seção condicional, carimbo oculto) em vez de mostrá-los; mantém Palavras-chave e Criador no Info e no XMP.
- Comprimir por cima recusa quando o resultado não fica menor (o original fica como estava).
- Máscara de transparência (/SMask) não vira JPEG; imagem com máscara /Matte não é reduzida sozinha.
- Cópia para a web (linearizar) mantém o /Info escrito direto no trailer.
- Markdown: & e "1. ", "- ", "+ " no começo da linha não viram entidade nem lista.
✅ (14/12) PDF/A mantém do XMP antigo os blocos de esquemas que não reescreve (fatura Factur-X/ZUGFeRD fx: e o pdfaExtension
dela; `descricoes_de_fora`). Ficam: PDF/A tira as chaves próprias do Info; bloco que mistura dc/xmp/pdf com outro esquema sai inteiro.

Auditoria de 08/12, quarta rodada (edição de conteúdo e comentários), corrigido com teste:
- Editar texto em fonte recortada ("ABCDEF+Calibri"): letra nunca usada nessa fonte na página vai em Helvetica (sumia).
- Editar linha com negrito, cor ou expoente no meio: recusa com aviso (o estilo sumia). Vale também para Substituir e
  refluxo: uma linha mista desfaz a operação inteira com a mensagem.
- Editar comentário tira o /RC antigo (o Acrobat mostrava o texto velho).
- Apagar comentário leva respostas em cadeia e os balões delas.
- Brilho/contraste mantém o escaneado invertido (/Decode [1 0]) invertido.
- Trazer para frente/mandar para trás: a linha leva a cor, a fonte e o espaçamento dela.
- Caixa de texto cresce para baixo até caber o texto e recusa letra que a Helvetica não desenha.
✅ (14/12) Caixa de texto, carimbo e nota em página com /Rotate 90/180/270 saem de pé na tela (aparência desenhada na vista,
/Matrix leva à página; conferido no poppler nos quatro giros). Ficam: sublinhado/riscado e o ^ do Inserir
seguem o eixo x da página (certo para texto deitado na página; texto desenhado girado pede o sentido da letra); imagem dentro de recorte compartilhado pode perder o recorte ao reordenar (suspeita).
Conferir no app em 11–12/12: editar texto num PDF do Word (fonte recortada) e uma linha com palavra em negrito.

A conferir na auditoria (limites deixados de propósito, todos com `shortcut:` no código):
- Criar tags: sem tabelas nem artefatos (títulos e listas entraram em 02/12); traços e Form XObject ficam fora (o PDF/UA reclama).
- ✅ Espaço entre linhas e rubrica seguem o /Rotate da página (corrigido no mesmo dia, com teste de página a 90°).
- ✅ Rubrica grava a imagem uma vez só (`desenhar_imagem`). Efeito: brilho/contraste numa rubrica muda todas (a tarja já trata imagem repetida).
- ✅ (07/12) Copiar imagem (Ctrl+C) descomprime no fundo: a janela só copia o fluxo da imagem e o que ele aponta (espaço
  de cor, paleta, ICC; a /SMask fica de fora, a foto já saía opaca) num documento à parte (`foto_do_objeto_para_ler`, com teste).
- ✅ (14/12) Comentário sem /AP (Okular, pdf-lib, scripts) ganha desenho ao abrir, pelo tipo, cor (/C, /IC, /DA) e
  espessura (`desenhar_comentarios_sem_aparencia`); a tela desenha do documento, sem marcar como alterado. Trocar a cor
  depois funciona. Vale também para anexo aberto numa aba e para o resultado do Juntar. Ficam: documento assinado (não mexe),
  anotação escrita direto na lista /Annots. ✅ (14/12) Sinal de inserção, carimbo (título pelo /Name), clipe e som também.
- ✅ Links escritos direto em /Annots viram objeto à parte e ganham descrição (02/12, com teste).
- Revisão independente do dia (01/12, à tarde): 4 corrigidos com teste (cor de forma preenchida virava bloco sólido;
  máscara com acento saía errada no Acrobat, agora só ASCII; letra fixa da máscara "comia" dígito; ^ do Inserir no
  lugar errado em página girada). Descrever campo/figura confere o tipo do objeto (id velho depois do Ctrl+Z).
  Corrigidos depois: as listas do painel se releem na edição, no Ctrl+Z e na troca de aba; marca d'água aplicada
  de novo reusa a camada; criar_tags tira as marcas /MCID antigas antes de marcar; definir_cor troca sc/scn.
  JPEG CMYK (02/12): o crate image desinverte o JPEG com marca Adobe (vermelho testado sai vermelho); JPEG com
  /Decode e sem a marca Adobe agora é recusado (Copiar área) em vez de sair com as cores trocadas.
- 02/12: Formulários ▸ Botão (Limpar formulário ou Imprimir, /ResetForm e /Named /Print; no FeatherPDF o clique
  faz o mesmo; botão de outra ação avisa que não roda). O teste de ícones agora cobre a lista da faixa de campos
  (o `click` não existe no catálogo e passaria despercebido). Limite: o rótulo do botão é o nome do campo.
- 02/12: Tarja ▸ Código (Dado pessoal, Confidencial, Sigiloso); Imprimir ▸ Formulário ▸ Só os campos (a prévia
  sai de uma cópia sem o conteúdo). A janela de impressão é auxiliar e a captura não a mostra: conferir no app.
- Revisão independente de 02/12 (6 achados, todos corrigidos com teste): "Só os campos" valia escondido em
  documento sem campos; prévia aceitava desenho atrasado do outro modo; ResetForm com /Fields limpava tudo;
  rótulo do botão novo sem tradução; marca Adobe procurada como palavra solta (e sem exigir CMYK; /Decode
  neutro recusado); molduras vazias e botões iam para o papel em "Só os campos" (agora só campos com valor).
  Limite: a prévia em "Só os campos" clona e reabre o PDF a cada página (lento em PDF grande). Guardar a cópia pela geração foi
  descartado: a geração não identifica o documento da aba, e uma prévia de outro PDF seria pior que a lentidão.
- 02/12, robustez em 40 PDFs reais (só na memória): nenhum pânico. Criar tags recusa com aviso os que já têm
  tags e os com imagem embutida no conteúdo (BI/ID/EI); Só os campos salva, reabre e desenha em todos; trocar a
  cor funcionou nos 3 com comentário. Extração de fotos: 117 de 537 não saíam; o diagnóstico mostrou JPEG
  embrulhado em Flate ([/FlateDecode /DCTDecode], 94) e paleta (/Indexed, 19). Os dois agora saem (só em
  Extrair imagens e Ctrl+C; o Comprimir não mudou): 531/537. Ficam 1 bit, JPEG 2000 e ASCII85.
- 02/12, operações do dia a dia nos mesmos 40 PDFs (salvar, comprimir a 150 dpi, achatar, girar, excluir
  página, tarjar uma área, ler objetos): todas salvam e reabrem, nenhum pânico.
- 02/12, tema escuro (captura): painéis e faixas novos certos. O aviso âmbar da tarja estava em 2,6:1; agora
  usa o texto do tema (4,9:1). Clarear `texto_escuro` para todos foi testado e descartado: o vermelho dos erros
  virava quase branco. Fica: o botão primário desligado ("Nada marcado", "Colocar na página") tem pouco
  contraste no escuro; vem do estilo do feather-ui, ver lá depois da 1.0.
- 02/12: faixas Editar, Comentar e Formulários em inglês e espanhol: rótulos novos cabem. `cargo check
  --target x86_64-pc-windows-gnu` do pelicano limpo (o caminho #[cfg(windows)] da impressão com Só os campos).
  O botão de comentário virou "Caixa de texto" (Text box / Cuadro de texto): antes dividia a chave "Caixa" com a
  caixa de marcar dos formulários e saía "Casilla" em espanhol.
- 02/12: Caixa de lista (campo /Ch sem combo). Antes, preencher uma caixa de lista vinda do Acrobat trocava a
  aparência por uma linha só com o valor (o sinal de combo nunca era lido); agora desenha todas as opções com a
  escolhida realçada.
- Segunda revisão independente de 02/12 (formas, polígonos, extração, caixa de lista): só a caixa de lista tinha
  defeitos, todos corrigidos com teste. A aparência rola até a opção escolhida quando ela não cabe; /Opt no campo
  pai passa a ser lido; as linhas clicáveis na tela saíram (escondiam opções que não cabiam e desalinhavam nas do
  Acrobat): a caixa de lista usa a suspensa na tela. Polígono não troca mais a escala da planta nem diz "Área".
- 02/12: texto novo com letras fora da Helvetica entra com fonte do computador (Type0/Identity-H, programa
  embutido uma vez só por documento, /ToUnicode). No caminho apareceu um defeito de ontem: o nome PostScript era
  lido do primeiro registro, e na DejaVu (e outras) ele é o do Macintosh, que não decodifica: a fonte era
  descartada também no "voltar à família" da edição. Agora vale o primeiro registro legível. A varredura geral
  de fontes respeita itálico/negrito. Limite: se nenhuma fonte comum tiver a letra, a varredura lê todas as
  fontes do computador na thread da janela (pode demorar na primeira vez).
  Editar (clique duplo) uma linha com letra que nem a fonte dela nem a Helvetica têm: a linha é refeita com
  fonte do computador no mesmo canto, tamanho e cor (a cor lida do desenho, como na caixa de edição). Limite: o
  espaçamento de letras original (Tc/Tz) não é lido.
- 02/12: a Nuvem de revisão virou comentário (/Polygon com /BE /S /C, como no Acrobat): entra na lista, troca
  de cor e sai; antes era desenho fixo na página. Também na aba Comentar. Fontes do sistema carregam em segundo
  plano ao abrir (20 ms aqui, com o cache quente; antes no view da faixa Editar).
- 02/12: Ler em voz alta usa a voz do sistema (spd-say/espeak-ng, say, System.Speech). Conferir em 11–12/12 no
  Snap: o confinamento pode não deixar chamar o spd-say de fora (a mensagem pede para instalar a voz).
- Nona revisão (02/12, 681fed9..78f7c10): corrigidos remover anexo de clipe sem levar balão e respostas,
  texto corrido e voz do documento anterior ao trocar de aba, voz que seguia ao rolar de página, acentos na voz do
  Windows, clipe fora do canto em página girada ou com CropBox indireto, `spd-say -C` calando o leitor de tela
  (agora espeak-ng primeiro e o cancelar só quando foi o spd-say), página densa demais para argumento (texto vai
  pela entrada padrão). O botão da voz volta sozinho (conferência a cada
  segundo enquanto fala) e Ctrl+Shift+H no texto corrido avisa que a rolagem automática é só na vista de página.
  spd-say sem módulo de saída sai na hora e a barra diz "Lendo…": só acontece sem espeak-ng (tentado antes).
- Décima revisão (02/12, 426dfb1..7eeaced, fundo/marcas/Bates): corrigidos marca atrás escondida sob o fundo
  quando algo entrou entre os dois, duas marcas na página trocando de imagem/opacidade (nomes únicos), fundo
  comprimido não reconhecido, contagem dobrada no Remover, e editar um objeto da página fundindo fundo, marcas,
  cabeçalho, números e Bates no conteúdo (agora a edição de objetos não os vê e os devolve no lugar; a tarja
  continua vendo a página inteira). Fica: uma página com um fluxo "q" solto do próprio PDF
  pode perder esse "q" no Remover (a conta q/Q fica par). (A imagem da marca no arquivo saiu na 11ª revisão.)
- 02/12: /Resources escrito direto num /Pages (sem referência) não era achado pelo lopdf: a edição de objetos
  ficava sem fontes e imagens e a tarja não trocava a imagem sob a caixa (2 dos 25 PDFs reais). Agora
  `recursos_da_pagina` cobre esse caso em todo o núcleo e a tarja achata as páginas antes.
  Também a extração de texto (lopdf) dava zero letras nesses arquivos (busca, copiar, exportar): ao abrir, o
  /Resources escrito no /Pages vira objeto com referência (mesmo desenho, conferido pixel a pixel nos 25).
- 11ª revisão (02/12, noite): corrigidos imagem de marca trocada/tirada que ficava no arquivo (os nomes sem
  uso saem dos recursos da página), tarja tirando o /Alt de propriedades divididas com outras páginas (agora
  cópia só da tarjada), /Pages sem /Type na abertura, marca antiga tirada antes de validar a nova, relatório da
  comparação (caminho canônico na proteção, página "da antiga", mudança só de espaços).
  A proteção do relatório olha também as outras abas.
- Depois da 1.0: subconjunto de fonte no texto novo com letras fora da Helvetica (hoje o programa TrueType vai
  inteiro, centenas de KB por fonte); pede um subsetter (crate nova), não entra perto do congelamento.
- 02/12, tarde, varredura nos 25 PDFs reais (só ok/erro): marcadores pelos títulos, endireitar, tirar pontinhos,
  descrever links, criar tags e, nos 3 com formulário, duplicar/mover/excluir campo — sem travamento, todos relidos
  com o mesmo número de páginas.
- Oitava revisão (02/12), corrigida com teste: Endireitar girava de novo a cada vez (os pixels seguem tortos;
  agora a página ganha a marca /FeatherPDFEndireitada e é pulada) e escolhia ao acaso entre o scan e a /SMask dele
  (máscara fora das candidatas); gira em volta da CropBox. Duplicar esvazia também campo somente leitura/calculado;
  Excluir tira o campo do /CO mesmo no meio da hierarquia; setas e Excluir valem para todos os pedaços do nome.
  Anotados: imagem em duas páginas com tamanhos diferentes usa o maior; imagem espelhada inverte o sinal; setas
  numa página com /Rotate 90 andam no sentido do PDF, não da tela.
- 02/12: Clarear fundo, Limpar caderno e Tirar pontinhos só mexem na imagem que cobre metade da página ou mais
  (o scan). Nos 25 PDFs reais o filtro antigo (qualquer imagem com cara de papel) clareava 191 imagens, das quais só
  16 eram scans: um fluxo com "Clarear fundo" em documentos comuns desbotava gráficos e logotipos.
- Sétima revisão (02/12), corrigida com teste: LZW danificado (o lopdf devolve calado o que decodificou) ou com
  /DecodeParms em array virava fluxo cortado ou imagem errada no Comprimir; agora o weezl confere o marcador de fim
  antes, só converte filtro único e o array de um dicionário vira o dicionário. Varinha: "Introdução" em vários
  capítulos ficava de fora (cabeçalho corrido agora exige a mesma altura) e nota de margem girada virava marcador
  (texto em pé fica fora); a varinha roda fora da thread da janela. Anotado: a fonte das listas não segue q/Q.
- 02/12: Marcadores ▸ varinha cria o sumário pelos títulos, com /XYZ no topo do título. ✅ (07/12) O clique no marcador
  rola até a altura do destino (/XYZ, /FitH, /FitBH, /FitR), com 12 px de folga; página de lado (90°/270°), texto corrido e
  página a página continuam só na página. O link interno da página também (07/12: `LinkPdf::topo`, `links_com_topo`, `Nv::IrPonto`).
  Em 1 dos 25 PDFs reais o Criar tags acha títulos e a varinha não (régua de tamanho diferente: Tf×Tm × altura da caixa).
- Sexta revisão (02/12): corrigidos validade traduzida (datas separadas), /Params por referência no PDF/A-3,
  /Matte da máscara ao virar cinza e mensagem do /ByteRange (malformado × regravado/download cortado). O pico de memória do
  `quase_cinza` também (uma cópia RGB só). Anotado: PDF/A de terceiros sem OutputIntent ganha DeviceGray no Comprimir.
- 02/12, varreduras nos 25 PDFs reais (só ok/erro): texto, busca com Variações, Comprimir, metadados, Achatar,
  Criar tags, PDF/A-3b, assinaturas e todos os blocos dos Fluxos (tirar brancas, numerar, Bates, marca-d'água,
  cabeçalho, girar, normalizar, tarjar padrões, PDF/A) — sem erro nem travamento. Faixas em espanhol conferidas.
- 02/12: Comprimir grava em cinza o scan colorido sem cor de verdade (no máximo 1 ponto em 10 mil com diferença de
  canais acima de 40; caneta azul e carimbo ficam coloridos); o /ColorSpace e o /Decode seguem os canais do JPEG.
  Nos 25 PDFs reais: 6 ganharam imagem em cinza; Comprimir Padrão levou o conjunto de 21,0 MB a 14,5 MB (sem
  medir quanto disso é do cinza). Também: as 11 mensagens de erro do núcleo sem tradução ganharam en/es.
- Quinta revisão independente de 02/12 (PDF/A-3b, fontes, tags, limpeza), corrigida com teste: o PDF/A-3b punha no
  /AF anexo já removido (o objeto solto voltava ao arquivo; agora poda antes e mantém o /AF que havia); a regra
  das fontes sem uso deixava passar fonte visível desenhada por forma (recursos por referência ou herdados) —
  a verificação agora segue as formas desenhadas (Do) e página ilegível conta todas as fontes; o Converter só
  embute fontes do computador quando a verificação barra por fonte (página em branco: 888 KB → 25 KB); widget
  em duas páginas vira um /Form só; Tarja e Limpar tiram o PieceInfo de formas e imagens (o original do
  Illustrator com o texto tarjado). Filespec escrita direto (árvore de nomes, /FS de comentário) vira objeto próprio e entra no /AF.
- 02/12, PDF/A em 25 PDFs reais (só contagens): a verificação dava "fonte não embutida" para Type0 com
  /DescendantFonts por referência (fontes de subconjunto, já embutidas); corrigido com teste. A janela Converter
  ▸ PDF/A agora embute as fontes do computador antes, como o bloco dos Fluxos (o item "Fontes do computador" lista
  quais). Resultado: 25 de 25 convertem; antes 20.
- 02/12: PDF/A-3b (guarda anexos, com /AFRelationship e /AF). A verificação de PDF/A não impede mais por fonte
  sem uso citada só nos recursos das páginas (o PDF em branco do FeatherIO lista as 14 padrão e não virava PDF/A);
  fonte citada em forma, aparência ou campos continua contando. Os itens da verificação agora saem traduzidos.
  Captura da janela: FEATHERPDF_CAPTURA_PDFA=2|3.
- 02/12: versões de arquivo com senha de abrir abrem e comparam (a senha digitada fica só na memória do
  documento aberto, fora do Debug e do disco).
- Quarta revisão independente de 02/12 (folha, Versões ▸ Comparar, permissões, Variações), corrigida: o painel
  Versões guarda de qual documento é a lista (trocar de aba com ele aberto comparava a versão de A com B); cortar a
  folha encolhe junto as outras caixas; folha com zero em tudo fica sem botão (não cria passo vazio no Ctrl+Z);
  AES-256 deixa sempre o bit do leitor de tela (ISO 32000-2). ✅ (15/12) Variações segue Maiúsculas e Acentos
  quando ligados (o trecho comum da palavra conta como escrito); a raiz simples junta palavras próximas (casa/caso). ✅ (14/12) PDF R2 (RC4 de 40 bits) não diz mais "não deixa preencher/mexer nas páginas/leitor de tela"
  (bits que não existem nele) e, sem restrições, tirar a senha não pede a do dono.
- Terceira revisão independente de 02/12 (fonte do computador, nuvem, Bates em lote), corrigida com teste: a
  linha refeita usava o tamanho cru do Tf (com "1 Tf" + "12 0 0 12 Tm", do Quartz, saía com 1 pt) e descia ~2 pt;
  agora o tamanho é a altura da caixa e a base fica no lugar. Bates em lote só avança o número com o arquivo
  gravado (arquivo que falha não deixa buraco); primeiro número limitado a 6 dígitos, começa em 0 se quiser.
  ✅ (14/12) Linha girada (Tm/cm) que só entraria com fonte do computador: recusa com aviso em vez de voltar deitada
  (`direcao_da_linha`). Fica: escrever a fonte nova no mesmo giro; Tirar brancas depois do
  Bates tira páginas já numeradas (a ordem é do usuário).
- 02/12, conferência geral: suítes de core (185), io (34), ocr (4) e pelicano (102) verdes; clippy só com
  correctness/suspicious em core, io e pelicano: um aviso, `drop(tiff)` em io/lib.rs, proposital (fecha o
  empréstimo do buffer antes de gravar).
- Captura sem janela (01/12, `FEATHERPDF_CAPTURA_ABAS`): botões novos de Editar e Comentar e o atalho da tela inicial
  aparecem certos (a moldura de tecla vazia do atalho novo foi tirada). A faixa Editar passa de 1672 px: a coluna
  "Linhas mais separadas/juntas" empurrou Fonte para a borda (a faixa rola na horizontal, nada some).
  `FEATHERPDF_CAPTURA_PAINEL=acessibilidade|tarja|assinar|marca|comentarios` abre o painel na foto: Acessibilidade
  tinha "Salvar relatório" cortado na borda (botões foram para uma linha própria); Tarja e Assinar certos.
- Nada disso foi visto no app rodando: conferir nos testes de 11–12/12 (botões novos, ícones (`text-plus` não existe no catálogo: trocado por `plus`),
  `arrows-vertical`, `arrow-autofit-height`, `clipboard`; quadradinhos de cor; tela inicial com o atalho novo).

## Auditoria de 30/11/2026 (o que não estava em commit: tradução e correções do core)

Corrigido no mesmo dia: assinatura visível e linearização numeram as páginas sem repetir (`paginas_unicas`); a tarja
procura o título no XMP com as entidades desfeitas (`sem_entidades`; `"X" & Cia` escapado por outro programa ficava);
`xml()` único no core tira caracteres de controle (XMP do PDF/A e XFDF saíam inválidos; o io usa o mesmo); a comparação
é limpa ao trocar de aba (estava no Ctrl+Z) e não fica em "Comparando…"; a área lida só vale com leitura nova; o fluxo
só recusa sobrescrita pela extensão do modo (Word/Planilha não falham mais na mesma pasta); `#[cfg(unix)]` de volta no
teste certo; idioma inválido no `config.txt` é ignorado; tempo de abertura do F12 em en/es; 50 textos do feather-ui
traduzidos (do FeatherSheet); data mm/dd em inglês nos recentes; cache de imagens do hayro com foldhash de semente
aleatória (FxHash deixava montar colisão). Teste novo: `salvar_como_por_cima_de_outra_aba_recusa`.
Datas dos recentes agora no fuso do computador (`chrono::Local`, que já vinha por outra dependência).

## Interface em inglês e espanhol (30/11/2026)

`idioma.rs` + `dados/en-US.json` e `dados/es-ES.json` (mesmo esquema do FeatherSheet/FeatherDocs): o português do
código é a chave; `tr("…")` e `trf!("…", …)`. Configurações ▸ Idioma (gravado em `config.txt`; vazio segue o sistema).
Testes conferem que todo `tr`/`trf!` do código tem tradução nos dois idiomas, com os mesmos marcadores.
Foto: `FEATHERPDF_CAPTURA_IDIOMA=en-US` (ou `es-ES`) junto com `FEATHERPDF_CAPTURA`; a tela inicial foi conferida nos dois.
Erros do `featherpdf-core`/`-io`/`-ocr` (que não dependem da interface) se traduzem na hora de mostrar: `tr_erro`
procura o texto igual e depois um modelo com marcadores que case (o mais longo primeiro); os valores recolhidos passam
pelo mesmo caminho, inclusive dentro de um `trf!`. Barra de status e os ~20 lugares que mostram erro passam por ele.
Limites: texto do core montado em mais de um pedaço sem modelo, ou com chave literal (`“}”`), fica em português;
um texto novo no core só se traduz quando entra nos dicionários (nenhum teste cobra isso).

## Auditoria de 24/11/2026 (ponytail-audit, rumo à 1.0)

Três auditores (assinatura e senha; PDF/A, OCR, io e leitura de página; interface desde 14/11). Corrigido no mesmo dia:
- Edição em fundo ou OCR que termina depois de um "Salvar como" não volta o documento para o arquivo antigo (`App::editar` repõe a origem).
- Cópia tarjada/protegida/comprimida leva os próprios bytes e nome até o diálogo (`Pr::Pronto`/`Pr::Destino`): duas prontas ao mesmo tempo não se trocam.
- Link de site: `\` conta como separador no domínio mostrado.
- Assinatura íntegra fica âmbar ("quem assinou não foi verificado"), nunca verde; recusa assinar PDF só com restrições (cifrado com senha vazia) e certificado DocMDP nível 1; /ByteRange e /Contents achados pelo marcador do próprio /Sig; nome de campo livre; conferir PDF com senha avisa em vez de "sem assinaturas".
- Conteúdo de página lido com `decode_strict` onde é regravado ou conferido (objetos, sanitizar, PDF/A): um token estranho não apaga mais o resto da página; a busca da tarja lista as páginas que não leu e o fluxo em lote para nelas.
- Texto fora de BT…ET entra na busca e na tarja. A tarja tira o texto achado dos marcadores e do título/assunto/palavras-chave. Remoção na tarja em uma passada (era quadrática).
- PDF/A: ciclo de /Next não derruba mais o app; CMYK em Form XObject, Indexed e página ilegível impedem; /Annots por referência; vídeo/som/3D impedem; ação encadeada em /Next sai.
- "Tirar páginas em branco" do lote mantém página com degradê, anotação ou campo. Sanitizar tira camada oculta via OCMD. TIFF com teto de pixels. Trocar fonte só reaproveita fonte que o app embutiu inteira.
- Recuperação: documento sendo salvo mantém a cópia até dar certo; um tique por vez; pasta sem trava, `.tmp` pela metade e cópia que não abre não acumulam nem somem. Teste da gravação que falha.

Fica como está: `instancia::parar` é chamado ao fechar a janela e depois do `run` (o segundo não acha nada; inofensivo).

## Recuperação automática (23/11/2026, para a 0.1.10)

De 60 em 60 s, com alguma aba alterada (`Msg::Recuperar`), cada documento com `modificado()` é clonado e gravado em
fundo em `~/.config/featherpdf/recuperacao/<id>-<nome>.pdf` (pasta 0700, `.tmp` + rename; `recuperacao.rs`). O tique
apaga as cópias de quem não está mais alterado; salvar (`Msg::Salvo`) e fechar a aba apagam a do documento; fechar a
janela de propósito apaga a pasta. Na abertura, `recolher()` traz cada cópia como documento sem arquivo, nome
"<nome> (recuperado).pdf", e apaga o arquivo (a cópia nova sai no minuto seguinte). Limites (`shortcut:`): PDF com
senha fica sem cópia. Desde 21/12 só copia de novo se algo mudou. Teste `copia_volta_com_o_nome_e_some_quando_o_documento_sai`.
Conferido em 24/11 com o app de verdade: `.txt` aberto (documento não salvo), cópia em 1 min, `kill -9`, reabrir sem argumento → volta "queda (recuperado)"; no tique seguinte a cópia nova existe e a pasta da execução que caiu some.
Revisto no mesmo dia (auditoria): cada execução tem a sua pasta (`recuperacao/<pid>-<ms>/`) presa por `File::try_lock`;
na abertura só se lê a pasta com a trava solta (duas janelas do app não pegam nem apagam as cópias uma da outra); a
pasta lida fica até as cópias novas existirem (uma segunda queda no primeiro minuto não perde nada); depois de cada
gravação em fundo, `podar` tira a cópia de quem foi salvo ou fechado enquanto ela corria.

## Auditoria de 23/11/2026 (código desde 14/11)

- `.txt` em UTF-16 com BOM (Bloco de Notas "Unicode", `>` do PowerShell 5) vira PDF certo (`juntar::texto_do_arquivo`).
- O recuo no começo da linha do `.txt` fica (código e poemas perdiam a indentação).
- Tarjar e Proteger em fundo sugerem o nome do documento de onde saíram (`App::nome_da_saida`), não o da aba da frente.
- Ctrl+Shift+"+" gira a vista como no Acrobat (Ctrl e "=" sem Shift dá zoom): ficou assim de propósito.

## Texto (.txt) vira PDF (19/11/2026)

Abrir, arrastar, juntar ou pôr num fluxo um `.txt` faz um PDF A4 com o texto corrido (`juntar::vira_pdf`, que
substituiu o `e_imagem`; `DocumentoPdf::escrever_texto_corrido`): Helvetica 11, margem de 2 cm, quebra por palavra,
form feed abre página, tabulação = 4 espaços, uma fonte só no documento. UTF-8 (com ou sem BOM); senão Windows-1252.
Letra fora do WinAnsi vira "?" (shortcut: sem fonte Unicode embutida, como o `inserir_texto`). Teto de 20 MB. Testes:
`texto_corrido_quebra_linhas_e_paginas` (core) e `txt_vira_pdf_em_utf8_e_windows_1252` (app). Foto conferida
(`FEATHERPDF_CAPTURA_PDF=arquivo.txt` agora passa pelo mesmo caminho do app); a primeira versão saía de baixo para cima.
O documento convertido (texto ou imagem) leva o nome do arquivo de origem (`DocumentoPdf::nome_sugerido`): a aba
mostra "relatorio.pdf" e o "Salvar como" já sugere esse nome, em vez de "Documento sem título.pdf".

## Rolagem automática (19/11/2026)

Exibir ▸ Rolagem automática ou Ctrl+Shift+H (`Msg::RolagemAuto`): desce a 60 px/s (10 a 800), ↓/↑ mudam 20 px/s,
Esc ou o mesmo atalho param, e para sozinha no fim do documento. Um quadro a cada 16 ms (`Msg::RolagemQuadro`, passo
pelo tempo real com teto de 0,1 s para não saltar depois de a janela ficar parada). Teste:
`rolagem_automatica_liga_acelera_e_para_no_fim`. Foto da faixa conferida; a rolagem em si não foi vista na tela.
A PARIDADE-ACROBAT também ganhou apresentação, girar a vista e formato de data, que já estavam feitos.

## Girar a vista e datas nos campos (16/11/2026)

Feito (com teste): girar só a vista (Ctrl+Shift+= / Ctrl+Shift+-, botão no rodapé), de 90 em 90°,
por documento; o desenhador recebe o giro (`Visualizador::girado`) e a tela usa
`Aberto::geometria_vista`/`tamanho_visto`, então campos, comentários, busca, medidas, tarja e seleção
acompanham. Exportar, imprimir, OCR e comparar continuam vendo o arquivo como está. Campos de data
leem o formato do `AFDate_FormatEx`/`AFDate_Format(n)` (`featherpdf-core/src/datas.rs`): o que se
digita é lido na ordem do formato (com ano de 2 dígitos como o Acrobat, até 49 = 20xx) e gravado no
formato do campo; data que não existe é recusada.
Limites: (o giro da vista agora volta ao reabrir: 5ª coluna do `recentes.tsv`, 30/11) com a vista girada a Página escura
escurece também as fotos (como já acontecia em página com /Rotate); formato com hora (`h:MM tt`)
fica como foi digitado. Conferido só por captura, não no app aberto.

## Auditoria de 13/11/2026 (só anotada, nada corrigido ainda; 30 itens)

Lido no código, com o caso concreto. ✅ = corrigido (com teste). Ordem: o que perde arquivo ou vaza dado primeiro.

Precisa corrigir:
✅ 1. Tarja: letra só sai com o centro dentro da caixa (`tarja.rs:203`) e desenho só inteiro dentro
   (`tarja.rs:239`): metade de um dígito coberto continua copiável. Feito: letra sai com 10% coberta; desenho com 25% (traço longo que só passa fica).
✅ 2. Tarja não tira `/XFA` (cópia em XML do formulário), `/PieceInfo` (original do Illustrator) nem
   avisa dos marcadores (`tarja.rs:288`, `formularios.rs:123-134`). O Limpar e sanitizar já tira.
   Feito: XFA e PieceInfo saem; o painel da tarja avisa quando o PDF tem marcadores.
✅ 3. Ctrl+Z depois de "Salvar como" volta a origem antiga e o Ctrl+S grava por cima do original
   (`main.rs:816`, `voltar`): guardar a origem antes da troca e reaplicar com `gravado_em`.
✅ 4. Mesmo arquivo em duas abas: o segundo Ctrl+S apaga o que o primeiro salvou (`main.rs:1111`,
   `entrar`): se já há aba com a mesma origem, ir para ela.
✅ 5. "Tirar senha" sem passo de desfazer: Ctrl+Z de edição anterior traz a senha de volta
   (`proteger.rs:152-157`): passar por `self.editar`.
✅ 6. "Salvar como" por cima do original assinado pula `original_sem_assinatura`
   (`main.rs:1394-1395`): conferir quando o destino é a própria origem.
✅ 7. Desenho de trecho acima de 20 MP falha e é pedido de novo sem fim (`main.rs:1482-1485`,
   io `lib.rs:513`): limitar a área do trecho a 20 MP e pedir de novo só no `Ok`.
✅ 8. Windows: salvar por cima do arquivo mapeado (`io lib.rs:431-436`) deve falhar; sem mapa no Windows.
   Feito sem rodar no Windows: lá a vista lê da memória (mais RAM em PDF grande).

Deveria corrigir:
✅ 9. A tela monta as camadas (links, medidas, busca, campos) de todas as páginas a cada quadro
   (`tela.rs:833`); os links percorrem a árvore de páginas 2× por página. Só as perto da tela.
✅ 10. Tarja grava a largura de cada letra apagada (`tarja.rs:212`): somar as seguidas num número só.
✅ 11. "Achar CPF, CNPJ…" só lê o conteúdo da página (`tarja.rs:157-159`): ler valor de campo e nota.
✅ 12. Sanitizar não vê anotação escrita direto em `/Annots` (`sanitizar.rs:216-239`).
✅ 13. Cartão da assinatura verde mesmo com mudança depois dela (`assinar.rs:291`): âmbar se `!cobre_tudo`.
✅ 14. Miniaturas da aba Páginas ficam brancas depois do zoom (`organizar.rs:260-261`): usar `geracao_fundos`.
✅ 15. Página apagada continua na tela até o desenho novo chegar (`main.rs:762`, `tela.rs:809`):
    limpar `desenhadas` quando o número de páginas muda ou páginas mudam de lugar.
✅ 16. `objetos` só cresce e é lido na thread da janela ao rolar com Selecionar (`edicao.rs:359`):
    soltar em `soltar_longe`.
✅ 17. Com a busca aberta, cada edição relê todas as páginas na thread da janela (`main.rs:1277-1281`).
✅ 18. Juntar PDFs com campos de mesmo nome cria campos raiz repetidos (`paginas.rs:218-224`): `nome_livre`.

Bom ter:
✅ 19. `mailto:` vai inteiro ao programa de e-mail (`navegar.rs:391-406`); `?attach=` anexa arquivo.
✅ 20. IP da assinatura vem por HTTP puro de api.ipify.org (`io lib.rs:906-909`); tirar, deixar MAC e nome.
    Feito em 30/11: só MAC e nome do PC, nada sai pela rede.
    Decidido (13/11/2026): fica como está, a pedido do usuário (recurso dele; o IP só é buscado se a pessoa marcar).

Segunda leitura (scripts, páginas, OCR), também conferida no código:
✅ 21. Nome de campo vindo do PDF entra sem escape no comentário `/* … */` do JavaScript que o app grava
    no cálculo (`regras.rs:232`, `:322`): campo chamado `a */ app.launchURL(…); /*` injeta código que
    o Acrobat roda. Recusar ou escapar `*/` em `chave()`.
✅ 22. Script: o limite de 20 milhões de voltas é por chamada de função no Boa, não pela execução toda;
    laço que chama função ou regex catastrófica prende um núcleo para sempre e o Rodar fica
    desligado (`scripts.rs:99-109`). Sem limite de memória: `new Array(2**30)` derruba o app e
    perde as abas não salvas. Saída: rodar num processo filho com prazo e teto de memória.
    Feito: processo à parte (`--rodar-script`), prazo de 120 s; memória: oom_score_adj 1000 no
    Linux (o sistema derruba o script, não o app). Botão Parar no lugar do Rodar enquanto roda.
✅ 23. Caixa da página é o CropBox cru, sem recortar pela MediaBox (`paginas.rs:279`); o Hayro desenha
    a interseção. CropBox maior que a MediaBox desloca a camada do OCR, a numeração e as camadas.
✅ 24. OCR de novo duplica a camada de texto: `sem_texto` só é calculado ao abrir a janela e não é
    esquecido depois do Aplicar (`ocr.rs:214`, `:239`); "Todas", o fluxo em lote e o
    "Pesquisável" da região fazem o mesmo. Ctrl+F acha cada palavra duas vezes.
    Feito: OCR da janela e do lote trocam a camada (`trocar_camada_ocr`); na região, o "Tornar pesquisável" vale uma vez por leitura (volta a valer no Ctrl+Z).
✅ 25. OCR "Aplicar" (com "Limpar o fundo") roda na thread da janela (`ocr.rs:328-389`).
✅ 26. Juntar/inserir PDF descarta o sumário do outro e resolve os destinos com nome dele pelos nomes
    deste (`paginas.rs:213-214`): sumário some e links de LaTeX pulam para a seção errada.
✅ 27. Rótulo de página (i–iv, 1–100): página duplicada, colada ou inserida ganha a posição como
    rótulo ("11" entre "6" e "7") (`rotulos.rs:189`).
    Feito: a nova leva o nome da anterior ("6", "6", "7").
✅ 28. Dividir colunas corta página com /Rotate 90 em faixas de cima e de baixo (`paginas.rs:417-440`).
    Feito: página deitada fica inteira (e o aviso diz).
✅ 29. Dividir por tamanho copia o documento inteiro duas vezes a cada medida (`divisao.rs:62`).
    Feito: `extrair` não copia de novo (uma cópia por medida). Medir sem gravar fica de fora
    (13/11): a estimativa erraria a compressão; a busca já faz poucas medidas por parte.
✅ 30. Página em branco inserida não copia o /Rotate da vizinha (`paginas.rs:178-188`).
Baixo risco, fica (13/11): servem aos testes com o mouse no app de verdade; quem as usa já controla o ambiente (LD_PRELOAD faria mais).
`FEATHERPDF_ROTEIRO_*`, `PELICANO_ROTEIRO` e `PELICANO_GRAVAR` (este roda o ffmpeg)
valem também no executável de release; só quem já controla o ambiente usa.

Verificado e sem problema: 450 PDFs estragados de propósito (bytes trocados, cortados, números
enormes) abertos, analisados, serializados e desenhados sem queda nem travamento. Criptografia
(getrandom, AES-256), links (só http/https/mailto), anexos (só salvar), fórmulas de campo (sem
interpretador JS), scripts (sem arquivo, rede nem processo; rodam numa cópia), mover páginas,
atributos herdados, ids de objeto, OCR sem internet e com página girada.
Item 7: com o laço confirmado, basta um monitor 4K a 100% (área de ~7000×3900 > 20 MP).
Item 8: não dá para rodar aqui; conferir no Windows.

✅ Menores: painel lateral de miniaturas em branco fora da aba Páginas (`tela.rs:762-769`);
VERMELHO e VERDE repetidos em vários arquivos; marcadores de páginas apagadas ficam sem destino;
o painel Versões não avisa que o Ctrl+S tira as versões guardadas. Feitos os quatro.

## Modo escuro (13/11/2026)

Corrigido: imagem quase toda branca (logotipo em fundo branco, página escaneada) escurece junto
na Página escura (antes ficava um bloco branco, e o PDF escaneado não escurecia nada); a barra de
rolagem da faixa ficou fina e escura no tema escuro; nome de arquivo comprido não empurra mais o
"salvo" e o × para fora da aba (o nome é cortado com "…"); "Pesquisar comandos…" cabe inteiro; "Início" ativo da tela inicial (e o
"Ver mais ferramentas", os chips da tarja) em vermelho claro no escuro, antes vermelho sobre vermelho;
"Gráfico para dados" na Converter não cobre mais o nome do grupo.
Etiquetas e cartões de situação (comparar, PDF/A, preflight, reconhecer assinatura, aviso da tarja,
cartões dos fluxos, OCR aplicado) com fundo claro e texto escuro fixos: no escuro, fundo translúcido
da mesma cor e texto clareado (`inicio::fundo_claro`/`texto_escuro`). O calendário dos campos de data
tinha fundo branco fixo e o mês, na cor de texto do tema, sumia nele: passou às cores do tema. Limite: foto de produto em fundo branco também
escurece (mais da metade branca); página girada escurece tudo, fotos incluídas. Sem conferir no
app aberto, só pela captura (`FEATHERPDF_CAPTURA_ESCURO`, `FEATHERPDF_CAPTURA_PAGINA_ESCURA`).

## Auditoria de 11/11/2026

Corrigido neste dia:
- PDF malicioso: todo fluxo descomprimido tem teto de 256 MB (bomba de compressão no /ToUnicode
  derrubava o app ao abrir); fórmula de campo com milhares de parênteses é recusada (estourava a
  pilha ao digitar); tabela /W com faixas enormes tem teto; árvore /Dests com /Kids repetido não
  multiplica a busca.
- Tarja: as marcas são descartadas ao trocar de aba, abrir outro arquivo, editar ou desfazer (caíam
  na página errada e o texto ficava legível); imagem usada em várias páginas é apagada numa cópia
  só da página tarjada; /ActualText e /Alt dos elementos de estrutura da página saem.
- Comprimir e extrair/dividir páginas para arquivo mantêm a senha do PDF; tirar anexos tira
  também os do /AF (fatura PDF/A-3).
- Comprimir sem cópia recusa PDF assinado e fecha a aba antiga do arquivo trocado.
- Marcador e link escolhidos e comentário pendente não passam para a outra aba; "Juntar" confere a
  aba pelo id; cancelar o "Salvar como" do fechar não fecha a aba no próximo Ctrl+S; abrir um
  arquivo só reaproveita a aba do Ctrl+N intocado (foto ou imagens de uma página não se perdem).
- Ctrl+S confere assinatura pelo mapa do arquivo, sem o teto de 128 MB.
- `instancia.txt` com permissão 0600 e pedido com teto de 64 KB.
- Ordem de Tab "por linhas" em faixas (o sort não era transitivo e podia entrar em pânico);
  número "1,234.56" lido como 1234,56.

Segunda auditoria do dia (sobre o que entrou):
- Tarja: dois nomes (/Im1, /Im2) da mesma imagem passam os dois para a cópia tarjada.
- Tirar um anexo tira também do /AF; medir anexos sem /Size tem 64 MB para todos juntos; a busca
  conta também o anexo binário no teto.
- Referência solta no sumário não desalinha o marcador escolhido do que é editado.
- Excluir, mover e colar páginas mantêm o nome lógico de cada página (/PageLabels refeita).
- Link em edição é esquecido depois de qualquer edição; girar imagem só troca largura/altura do
  painel se girou; o nome lógico da barra de baixo fica guardado até a próxima edição; elementos
  de estrutura lidos uma vez por tarja.
- Comprimir sem cópia não fecha a aba que tem algo por salvar.

Ficou para depois:
- ✅ (19/11) Anexar arquivo, Copiar/Recortar páginas, abrir o Ctrl+F (objetos, campos e anexos),
  achar e aplicar tarja, proteger com senha e levar ao FeatherDocs rodam fora da thread da janela.
  Edição feita assim (`App::editar_fora`, `Msg::EditadoFora`) roda numa cópia e só entra se o
  documento não mudou no meio (mesmo documento e mesma `scripts.rodada`); senão é descartada com
  aviso, para não apagar a mudança feita enquanto rodava. Recortar só exclui se a seleção ainda é a
  copiada. Teste: `edicao_fora_da_janela_nao_apaga_o_que_mudou_no_meio`.
- ✅ Cache `objetos` só cresce ao rolar documento enorme: já resolvido em 969a903 (`soltar_longe` guarda só as
  páginas perto da tela; com a busca aberta guarda todas, porque os achados apontam para elas).
- Fica como está (decisão de 19/11): o "salvar antes de fechar" grava na thread da janela. A aba ou a janela
  fecha logo depois, então a espera é só antes de fechar; levar para outra thread mexeria no fechamento de
  várias abas, onde um erro perde arquivo.
- ✅ (24/11) Tarja de texto desenhado sem `Tf` (fonte vinda de `gs` com /Font): `fontes_de_gs` em `objetos.rs`; teste `tarja_acha_texto_com_fonte_do_gs_sem_tf`.
- ✅ (24/11) Link de site: o primeiro clique mostra o domínio na barra (`https://banco.com@golpe.net` → golpe.net), o segundo abre.
- ✅ (24/11) `instancia.txt` velho depois de travar: a instância seguinte apaga quando ninguém escuta na porta.

## Audit de 04/11/2026

Corrigido neste dia:
- Ctrl+Z com teto de peso (512 MB), além dos 20 passos: PDF grande não enche a memória (issue #2).
- Depois de cada edição, o PDF é regravado e reinterpretado em outra thread: a janela não para
  (issue #3). Quem desenha, imprime ou exporta nesse meio-tempo espera o desenhador novo.
- Arquivos de passagem (imprimir, levar ao FeatherDocs/FeatherSheet) saem do /tmp comum e vão
  para `~/.config/featherpdf/temporarios` (0700).
- Modelo de OCR já baixado é conferido pelo hash, não só pelo tamanho.
- `PARIDADE-ACROBAT.md`: seções 1 e 17 conferidas de novo.

- Salvar (Ctrl+S e "Salvar como") grava em outra thread. Enquanto grava, a aba e a janela não
  fecham; edição feita no meio continua por salvar; falha volta a marcar "não salvo". O "salvar
  antes de fechar" continua na thread da janela (a aba fecha logo depois).
- Segundo audit do dia: o desenhador em segundo plano tem uma thread só e um pedido na fila
  (segurar Ctrl+Z num PDF grande juntava dezenas de cópias); o teto do Ctrl+Z vale para todas as
  abas juntas; colar texto troca TAB por espaço e recusa o que não cabe na página; "Comentários"
  no Sanitizar não tira vídeo, som nem 3D.

Medido em 16/11 (abaixo); falta ver as telas novas rodando.

## Medição de 08/12/2026 — a mesma de 16/11, com a versão de hoje (depois da auditoria)

Mesmos PDFs (manual de 134 p., planta A1 de 5 p., manual juntado 8× com o pdfunite = 1072 p., 92 MB), release,
um por vez, com outro build (feathersheet) rodando junto em parte do tempo (carga ~3).

| Etapa | Manual 134 p. | Planta A1 5 p. | 1072 páginas |
|---|---|---|---|
| Abrir | 19 ms · 45 MB | 69 ms · 71 MB (pico 115) | 189 ms · 184 MB (pico 261) |
| Rolar tudo a 100% | 1,4 s · 188 MB | 2,5 s · 313 MB | 12,2 s · 544 MB |
| Rolar tudo a 200% | 1,8 s · 272 MB | — | 19,4 s · 556 MB |
| Miniaturas de todas | 0,43 s | 1,9 s | 6,0 s (232 guardadas) |
| Buscar "de" | 49 ms (812) | 119 ms | 1,1 s (6496) |
| Salvar como | 25 ms (pico 294) | 76 ms (pico 380) | 235 ms (pico 791) |
| Juntar duas cópias | 37 ms (pico 312) | 24 ms (pico 429) | 0,44 s (pico 953) |
| **Fechar: agora** | **33 MB** (era 28) | **27 MB** (era 25) | **45 MB** (era 31) |

Igual ou melhor que em 16/11 em quase tudo (rolar a 200% caiu de 30 s para 19 s nas 1072 páginas; abrir +5 MB).
Fica: depois de fechar sobram 2–14 MB a mais que em 16/11 (no de 1072 páginas, 45 MB contra 31): ver o que
guarda isso (cache de fontes do sistema, lista de abas, monitor?) se crescer em sessões longas.

## Medição de 16/12/2026 — RAM com 300 páginas de texto e fotos (sem otimizar)

Teste `medir_300_paginas` (pelicano, `cargo test -p featherpdf-pelicano medir_300_paginas -- --ignored --nocapture`, perfil
de teste com as dependências em opt-level 3). O próprio teste gera o PDF (texto corrido numa fonte só, 30 linhas por página e
uma foto 320×240 diferente em cada; 2,6 MB no disco, apagado no fim). RSS em MB acima do app vazio (26 MB):

| Etapa | RSS | Diferença | De quem |
|---|---|---|---|
| lopdf lê o arquivo | 6 | +6 | lopdf (objetos e fluxos ainda comprimidos) |
| hayro prepara | 10 | +4 | hayro (árvore de objetos dele) |
| aberto no app | 11 | +1 | nosso (tamanhos, rótulos, estado) |
| rolado até o fim, 100% (2 desenhos guardados, 3 MB) | 86 | +75 | ~64 MB hayro (cache de imagens decodificadas: 300 × 230 KB = 69 MB, teto de 256 MB), ~3 MB nossos (desenhos à vista), resto do alocador |
| esvaziado o cache de imagens do hayro | 22 | −64 | confirma que os 64 MB eram do cache do hayro |
| 5 edições com Ctrl+Z (5 cópias no histórico) | 62 | +40 | nosso: cada passo guarda um clone inteiro do lopdf (~5 MB cada) e a vista refeita |

Leitura: com PDF normal, aberto pesa pouco (≈11 MB); o que cresce ao rolar é o cache de imagens do hayro (até 256 MB,
liberado por `Visualizador::liberar_imagens`), e o Ctrl+Z cresce ~1× o documento por passo (até 20 passos).

✅ Corrigido em 16/12 (para a v0.3.2). Ao montar o teste apareceu: com uma caixa de texto por linha (`inserir_texto`), **cada
chamada criava uma fonte nova** (`fonte_estilo` em core inserir.rs: um dicionário com /Widths de 224 números), e o teto do Ctrl+Z
(`peso_na_memoria`) só somava os fluxos. Agora `fonte_estilo` reaproveita a Helvetica do mesmo estilo que já está no PDF (teste
`caixas_de_texto_do_mesmo_estilo_usam_uma_fonte_so`) e o peso conta todos os objetos (~150 bytes cada, ~200 a mais por
dicionário, mais os fluxos). Mesmo teste, 300 páginas × 30 caixas de texto + 1 foto por página:

| | Antes | Depois |
|---|---|---|
| Fontes no PDF | 9 004 | 5 |
| Arquivo | 13,5 MB | 4,1 MB |
| lopdf lê o arquivo | +304 MB | +23 MB |
| Uma cópia do Ctrl+Z (clone do lopdf) | +270 MB | +22 MB |
| O teto do Ctrl+Z achava que a cópia pesava | 2 MB | 15 MB |
| 5 edições com Ctrl+Z | +1 714 MB | +172 MB |

Das +172 MB das 5 edições, ~110 MB são as 5 cópias guardadas; o resto é a vista refeita a cada edição em segundo plano (outra
cópia, a gravação em bytes e o hayro relendo), que some quando termina.

✅ 22/12: a pilha do Ctrl+Z (`Historico`, core historico.rs) guarda inteiro só o passo mais novo; cada um abaixo, só os objetos
diferentes do seguinte. Mesmo teste: 5 edições +172 → +75 a +83 MB, o histórico todo pesa 15 MB (era isso por passo), e guardar um
passo leva 45 ms no perfil de teste (não medido em release). Na pior hora há duas cópias inteiras (o topo do desfazer e o do refazer).
Continua fora: a vista refeita a cada edição e o conteúdo das páginas já desenhadas que o hayro-syntax guarda.

## Robustez com PDF estragado (16/12/2026)

Teste `pdf_estragado_nao_derruba_nem_trava` (featherpdf-io) com 11 PDFs feitos no teste: cortado no meio, xref com
deslocamento errado, sem tabela xref, só o cabeçalho, objeto que falta, /Length grande e curto, página sem MediaBox, fonte
que não existe, árvore de páginas em ciclo e conteúdo com lixo. Abrir, desenhar a 1ª, buscar e salvar: nenhum pânico nem
trava (cada um numa thread com 20 s). Antes: cortado, sem xref e xref errado não abriam ("failed parsing cross reference
table", em inglês, ou "não possui páginas"). Agora a tabela é refeita (`reconstruir_xref`) e o documento fica `reparado`
(também quando o /Count promete mais páginas do que se acha, como na árvore em ciclo): aviso ao abrir e o Ctrl+S (e o
"salvar ao fechar") pede outro nome. Só o cabeçalho: mensagem clara (`DANIFICADO`). Ficam: página perdida no ciclo ou no
corte não volta (o original fica intacto); PDF cifrado e estragado não é refeito. ✅ (16/12) Os Fluxos em lote dizem no
resultado quais saíram de um recuperado (também no meio de um Juntar); a saída nunca é a entrada (regra que já existia).
✅ (16/12) Ao refazer a tabela, os dados de um fluxo com /Length direto que bate com o `endstream` são pulados: um "1 0 obj"
dentro de imagem ou conteúdo não vira objeto (teste `refazer_tabela_pula_obj_falso_dentro_de_fluxo`).
✅ (16/12) /Length por referência ou errado: pula do `stream` até o próximo `endstream` (o mesmo teste, que antes não abria,
agora abre com 1 página). Fica: um fluxo sem /Length certo que traga a palavra "endstream" nos próprios dados acaba antes da hora.

## Medição de 15/12/2026 — miniaturas fora da aba Páginas (issue #2)

`medir_sessao` (perfil de teste, não release) com um PDF de 120 páginas A4 de texto feito no gs (55 KB, apagado depois),
etapa nova "sair da aba Páginas": antes, as 120 miniaturas ficavam e a memória seguia em 43 MB; agora saem e cai para
34 MB (−9 MB, ~88 KB por miniatura em tela 1×; em tela 2× é 4×). A aba Páginas guarda até ~400 em volta da vista, que
ficavam presas até fechar o PDF ou editar. O painel Miniaturas também solta ao fechar; desenho que chega depois de sair é
descartado. Fica: o resto do que cresce ao rolar é do hayro/lopdf (ver 16/11).

## Medição de 16/11/2026 — memória e tempo (issues #2 e #3)

`FEATHERPDF_MEDIR=arquivo.pdf cargo test --release -p featherpdf-pelicano medir_sessao -- --ignored --nocapture`
abre, rola o documento todo a 100% e a 200%, faz as miniaturas, busca "de", salva, junta duas cópias e
fecha, com o tempo e a memória (pico e depois) de cada etapa. Os desenhos são feitos na hora, sem a placa
de vídeo. PDFs: manual de 134 páginas com ~300 fotos (11 MB), planta A1 de 5 páginas (51 MB) e o manual
juntado 8× (1072 páginas, 92 MB).

| Etapa | Manual 134 p. | Planta A1 5 p. | 1072 páginas |
|---|---|---|---|
| Abrir | 15–58 ms · 44 MB | 43 ms · 69 MB (pico 113) | 165 ms · 180 MB (pico 258) |
| Rolar tudo a 100% | 1,5 s · 186 MB | 2,5 s · 311 MB | 13,5 s · 540 MB |
| Rolar tudo a 200% | 2,6 s · 270 MB | — | 30 s · 552 MB |
| Miniaturas de todas | 0,45 s | 2,0 s | 7,2 s (232 guardadas) |
| Buscar "de" | 36 ms (812 achados) | 99 ms | 1,1 s (6496 achados) |
| Salvar como | 29 ms | 76 ms (pico 380) | 319 ms (pico 788) |
| Juntar duas cópias | 34 ms | 26 ms | 0,4–0,6 s (pico 950) |
| **Fechar: antes** | 232 MB | 186 MB | 292 MB |
| **Fechar: agora** | **28 MB** | **25 MB** | **31 MB** |

O app guarda só as páginas perto da tela (2 desenhos), então o que cresce ao rolar não é dele:
- **Cache de imagens do hayro vendorado** (`vendor/hayro/src/image.rs`: prontas 64 MB, comprimidas
  96 MB, brutas 96 MB): 130–257 MB. É de propósito (desenhar de novo a planta: 0,22 s com, 2,4 s sem)
  e era global, sem nunca esvaziar. ✅ Fechar uma aba agora esvazia (`hayro::liberar_caches`), junto
  com a análise das páginas, os fundos e as miniaturas que ficavam sem documento; "Liberar cache" no
  inspetor também.
- **hayro-syntax** guarda o conteúdo descomprimido de cada página já desenhada (~100 MB nas 1072
  páginas) até fechar. ✅ 23/12: o `Visualizador` troca o leitor por um novo, sobre os mesmos bytes, a cada 100
  páginas diferentes desenhadas (`Leitor`, featherpdf-io). `medir_rolagem` (release) com 1000 páginas geradas, só de
  texto denso (7 MB): +18 MB em vez de +37 MB, os mesmos 8,3 s. O manual de 1072 páginas não foi medido de novo.
- **lopdf** tem o documento inteiro na memória (~150 MB nas 1072 páginas) para editar; salvar e juntar
  dobram isso por um instante (pico de 788 e 950 MB). Também da biblioteca.
- Tempo: nada lento demais para o tamanho; rolar custa ~10–25 ms por página nova (o desenho em si).


## Auditoria de 19/10/2026 (código novo da leva dos 29 itens "planejado")

Nada disto foi conferido rodando a GUI. "Copiar como LaTeX" foi retirado a pedido do
usuário (19/10), e com ele o achado sobre `\alphax`.

### Precisa corrigir

1. ✅ (04/11) **"Limpar caderno" estraga fotos e logotipos.** Agora só limpa imagem grande e quase toda papel (`parece_papel`). `featherpdf-io/src/lib.rs`
   `limpar_caderno_jpeg` (chamado por `Msg::LimparCaderno` e pelo bloco do fluxo). O
   `limpar_fundo` passa *toda* imagem pelo filtro; o `clarear_fundo_jpeg` testa antes se a
   imagem parece papel (`niveis_do_papel`), o caderno não. Correção: a mesma checagem no
   começo, ou só imagem que cobre a página inteira.
2. ✅ (04/11) **Refluxo invade a coluna ao lado.** Linha sozinha usa a margem das linhas da mesma coluna. `featherpdf-core/src/refluxo.rs` (margem com uma
   linha só = folga da esquerda espelhada). Em artigo de duas colunas a linha da esquerda
   cresce até a borda da página, por cima da direita. Correção: com uma linha, usar o maior
   `caixa[2]` das linhas de texto da página que começam no mesmo x (±2 pt).
3. ✅ (já corrigido, conferido em 04/11) **Falso "pode faltar rubrica".** `featherpdf-pelicano/src/reconhecer.rs` (`CANTO`) +
   `featherpdf-core/src/reconhecer.rs` (`rubricas_faltando`). Número de página e rodapé
   impressos contam como tinta: num documento numerado a partir da página 2, a capa é
   apontada. Correção: passar como `ignorar` as caixas de texto do canto (o `conteudo(p)`
   já tem).

### Deveria corrigir

4. ✅ (04/11) **Fluxo em lote recarrega as fontes do sistema a cada PDF.** Agora `OnceLock`.
   `featherpdf-io/src/fontes.rs` `embutir_fontes_do_sistema` cria `fontdb::Database` e
   varre o sistema em toda chamada. Correção: `OnceLock<fontdb::Database>`.
5. ✅ (já corrigido, conferido em 04/11: roda em `spawn_blocking`) **Script trava a janela em PDF grande.** `featherpdf-pelicano/src/scripts.rs` `Sc::Rodar`
   roda na thread da janela e grava o documento inteiro duas vezes só para saber se mudou.
   Correção: o hospedeiro marca `mudou` nas operações que escrevem.
6. ✅ (10/11, os dois passam) **Testes novos da GUI nunca rodaram:** `edicao.rs` (`arrasto_gruda_na_guia_e_na_grade`)
   e `scripts.rs` (`script_escreve_le_e_erro_nao_mexe`). Rodar
   `cargo test -p featherpdf-pelicano` uma vez (com o teto de memória).

### Seria bom

7. ✅ (10/11) **Fonte sem `/Encoding` muda o apóstrofo.** Type1 sem /Encoding ganha /Differences com quoteright/quoteleft em 0x27/0x60 e a largura certa. `featherpdf-core/src/fontes.rs`: vira
   WinAnsi, e 0x27/0x60 (’ ‘ no padrão Type1) viram ' e `. Recusar essas fontes ou pôr
   `shortcut:` dizendo o limite.
8. ✅ (04/11) **Cada equação cria três fontes novas.** Reaproveita a fonte igual que já está no arquivo. `featherpdf-core/src/latex.rs`
   `inserir_equacao`: reaproveitar a fonte com o mesmo `BaseFont` já nos recursos.
9. ✅ (04/11) **Réguas roubam o clique na beirada.** `featherpdf-pelicano/src/edicao.rs`: só começar a guia
   se `self.achar(p)` não achar objeto.
10. ✅ (10/11) Menores: vírgula sobrando num `format!` do `latex.rs`; o bloco "Comprimir" do fluxo
    grava o documento uma vez a mais só para o relatório de tamanho. (Agora o "de X" só aparece quando um bloco anterior já gravou.)

### Não auditado

Assinatura digital (PAdES), criptografia de senha, PDF/A e OCR foram lidos por cima — são
onde um erro custa mais. Nada medido com PDFs reais do usuário.

## Leva dos 29 itens "planejado" (19/10/2026)

Feitos (menor versão que funciona, com teste no motor): Linearizar, Versões, Dividir
colunas, Frente e verso (capítulo na ímpar), Bates, Regras e validação, Campos calculados,
Ordem do Tab, Ordem dos objetos (sem agrupar/travar), Modo escuro, Comparar texto, Sobrepor
revisões, Visibilidade condicional, OCR por região, Tabelas do scan, Gráfico para dados,
Limpar foto de caderno, PDF para apresentação (.pptx), Reconhecer assinaturas (sem comparar
com referência), Fontes (embutir/trocar; sem subconjunto), Tipografia (tamanho, cor, letras,
palavras; sem entrelinha/alinhamento), Grade e réguas, Substituir com refluxo, Tabelas de
verdade (linha no meio/fim, coluna no fim), Fluxos em blocos (sem OCR/tabela/assinar no
fluxo), Scripts (feather-macros), Equações em LaTeX (só digitar → desenho).

~~Mesa infinita~~: tirada da lista em 24/11 (decisão do usuário; fica fora da 1.0). (**Resumir e traduzir com IA (MCP)** saiu em 10/11: decisão do usuário, nada de internet nem IA no FeatherPDF.) Depois, atualizar o
artifact de status.

## Resumo dos comentários em PDF (19/11)

Painel Comentários ▸ *Resumo PDF…* (`Rv::Resumo`, `revisao::resumo`): texto com cada comentário principal (página, tipo,
autor, data, estado) e as respostas, escrito num A4 novo pelo `escrever_texto_corrido`. Recusa gravar por cima do
documento aberto. Fica de fora: o resumo do Acrobat com a página ao lado e linhas ligando; o filtro do painel não vale
(vai tudo). Teste `resumo_lista_comentario_com_resposta_e_vira_pdf`.

## Faixa sem rolagem na janela estreita (23/12)
`src/encaixe.rs`: o grupo que não cabe vira botão com ▾ (`GrupoAbrir`/`DoGrupo`); as abas que não cabem vão para o
"Mais" (`abas_que_cabem`). Grupo novo na faixa: caber sozinho em 760 px e ter ícone em `icone_do_grupo`. O teste
`abas_e_paineis_cabem_na_janela_minima` abre as 9 abas, cada grupo e os 24 painéis em 760 × 480 (só a largura).
