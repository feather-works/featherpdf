# Paridade do FeatherPDF com o Adobe Acrobat Pro

**Data:** 19/10/2026 (revisão completa em 08/11/2026)

> Em 08/11/2026 a lista inteira foi conferida de novo no código: cada item ❌ e 🟡 foi procurado no motor e na tela (botão, menu ou janela). Só conta como ✅ o que dá para fazer no app. Entraram os recursos que estavam marcados errado como ❌ (comparar texto, fluxos em lote, scripts, Bates, marca d'água, imagens para PDF, Sanitizar, Dividir e Extrair, leitor padrão de PDF e outros).
**Base:** lista de funcionalidades do Acrobat, sem o que depende de internet, IA ou serviço da Adobe (24 seções, 649 itens).

## Resumo

Total: **649** itens. ✅ feito: **405** · 🟡 parcial: **36** · ❌ falta: **208**.

Ver a contagem por seção abaixo. Desde 10/11 (decisão do usuário) o FeatherPDF não tem nada que dependa de internet ou de IA: saíram da lista os serviços da Adobe (nuvem, compartilhamento, Acrobat Sign remoto, AI Assistant), as seções Compartilhamento e Inteligência artificial e os itens que pedem rede (PDF de página da internet, enviar formulário, procurar atualizações). O OCR local com o modelo latino embutido continua; os modelos baixados de outras línguas saíram. Contagem refeita a partir das linhas de cada seção.

| Seção | Itens | ✅ feito | 🟡 parcial | ❌ falta |
|---|---|---|---|---|
| 1. Visualização e leitura de PDF | 35 | 33 | 2 | 0 |
| 2. Edição de texto | 24 | 19 | 1 | 4 |
| 3. Edição de imagens | 18 | 13 | 1 | 4 |
| 4. Organização de páginas | 27 | 25 | 1 | 1 |
| 5. Criação de PDF | 21 | 9 | 3 | 9 |
| 6. Conversão e exportação | 33 | 19 | 4 | 10 |
| 7. Compressão e otimização de PDF | 41 | 25 | 0 | 16 |
| 8. OCR e digitalização | 22 | 13 | 2 | 7 |
| 9. Comentários e anotações | 40 | 33 | 0 | 7 |
| 10. Formulários PDF | 42 | 32 | 1 | 9 |
| 11. Assinaturas eletrônicas e digitais | 25 | 16 | 3 | 6 |
| 12. Segurança e proteção de documentos | 33 | 24 | 1 | 8 |
| 13. Hiperlinks, marcadores e navegação | 21 | 18 | 0 | 3 |
| 14. Camadas PDF | 18 | 9 | 0 | 9 |
| 15. Cabeçalhos, rodapés, marcas d'água e numeração | 33 | 30 | 1 | 2 |
| 16. Acessibilidade | 25 | 13 | 3 | 9 |
| 17. Impressão | 25 | 17 | 2 | 6 |
| 18. Produção gráfica profissional | 41 | 12 | 3 | 26 |
| 19. Comparação e análise de documentos | 14 | 9 | 2 | 3 |
| 20. Automação, processamento em lote e JavaScript | 32 | 10 | 2 | 20 |
| 21. Pesquisa avançada | 18 | 12 | 0 | 6 |
| 22. Recursos de engenharia, medições e PDF 3D | 28 | 8 | 1 | 19 |
| 23. Multimídia e documentos interativos | 18 | 1 | 1 | 16 |
| 24. Preferências e personalização | 15 | 5 | 2 | 8 |
| **Total** | **649** | **405** | **36** | **208** |

## Próximos lotes sugeridos

Os 15 itens ❌ ou 🟡 de maior valor para quem usa PDF no dia a dia, agrupados em 5 lotes.

Critério: uso diário de PDF, sem os itens exóticos (3D, geoespacial, PDF/X, PDF/E, trapping). Cada lote fica num entregável. Os itens entram uma vez só.

**Lote 1: ver e imprimir**
1. ~~Visualizar propriedades do documento (seção 1)~~: ✅ em 08/11 (Ctrl+D; o XMP aparece desde 01/12).
2. ~~Rotacionar temporariamente a visualização (seção 1)~~: ✅ na v0.1.9.
3. Configurar tamanho de papel (seção 17): ✅ (10/11). Imprimir ▸ Papel.

**Lote 2: páginas e arquivos**
4. Copiar e colar páginas (seção 4): ✅ (10/11). Copiar, Recortar e Colar páginas na aba Páginas, também entre PDFs abertos.
5. Alterar numeração lógica das páginas (seção 4): ✅ (10/11). Páginas ▸ Numeração lógica….
6. ~~TIFF → PDF (seção 6)~~: ✅ em 08/11 (G4/fax, LZW, JPEG, CMYK, várias páginas).

**Lote 3: edição de texto e imagem**
7. Modificar fonte (seção 2): ✅ (24/11). Editar ▸ Texto: lista de fontes do sistema (TrueType, embutida), Negrito e Itálico na linha escolhida.
8. Rotacionar imagens (seção 3): ✅ (11/11). Painel Imagem ▸ Girar.
9. Extrair imagens do PDF (seção 3): ✅ (10/11). Exportar ▸ Imagens ▸ Fotos do PDF.

**Lote 4: formulários e comentários**
10. Campo obrigatório em formulário (seção 10): ✅ (10/11). Regras e Tab ▸ Comportamento, com somente leitura e valor padrão.
11. ~~Definir formato de datas em campo (seção 10)~~: ✅ na v0.1.9 (AFDate).
12. ~~Editar comentários (seção 9)~~: ✅ em 08/11 (painel Comentários ▸ Editar; a caixa de texto redesenha o texto na página).

**Lote 5: navegação, marcas e acessibilidade**
13. Criar e editar marcadores (seção 13): ✅ (10/11). Criar (também dentro de outro), renomear, trocar a página, reorganizar e excluir no painel.
14. Editar e remover cabeçalho e rodapé (seção 15): ✅ (10/11). O painel abre com o texto do arquivo, Aplicar troca o anterior e há o botão Remover.
15. Verificar acessibilidade (seção 16): ✅ (01/12). Otimizar ▸ Acessibilidade lista e corrige (tags, idioma, título, descrições, ordem do Tab) e salva o relatório.

Os 15 itens estão feitos (02/12).

Os lotes 1 e 2 são os de maior uso no dia a dia.

## Observações


- A lista começou como leitura estática do código (08/11). Desde então os ✅ novos entram com teste automático e, quando têm tela, captura sem janela; o teste no app rodando fica para 11–12/12, antes da 1.0.
- Caminhos das evidências, relativos a `crates/`: gui = `featherpdf-pelicano/src`, core = `featherpdf-core/src`, io = `featherpdf-io/src`, ocr = `featherpdf-ocr/src`.
- O `README.md` já descreve OCR, anotações, formulários e tarja (a nota antiga sobre isso foi resolvida).

## Detalhe por seção

## 1. Visualização e leitura de PDF

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Abrir arquivos PDF. | ✅ feito | io abrir (Ctrl+O) |
| Abrir vários PDFs simultaneamente. | ✅ feito | abas de documento (main.rs `guias`) |
| Visualização por abas. | ✅ feito | abas de documento (tela.rs) |
| Visualização de página única. | ✅ feito | Exibir ▸ Página a página (e na barra de baixo): só a página atual, PageUp/PageDown trocam; a roda rola dentro da página e troca na beira dela |
| Visualização contínua. | ✅ feito | rolagem contínua da mesa (documento.rs mesa_paginas) |
| Visualização de duas páginas. | ✅ feito | Exibir ▸ Duas páginas, e Duas com capa (a 1 sozinha, depois 2-3, 4-5, como livro aberto) |
| Visualização contínua de duas páginas. | 🟡 parcial | linhas de duas páginas já rolam, sem modo separado |
| Modo de tela cheia. | ✅ feito | F11 (Msg::TelaCheia) |
| Modo apresentação. | ✅ feito | Exibir ▸ Apresentar (F5), desde a v0.1.8 |
| Ajustar página à janela. | ✅ feito | Msg::AjustarPagina |
| Ajustar à largura. | ✅ feito | Msg::AjustarLargura (main.rs) |
| Ajustar à altura. | ✅ feito | Msg::AjustarAltura (botão Altura) |
| Zoom personalizado. | ✅ feito | caixa do zoom aceita o percentual digitado (Msg::CampoZoom) |
| Zoom por seleção de área. | ✅ feito | Exibir ▸ Zoom ▸ Área: o retângulo arrastado enche a tela (11/11; regiao.rs Uso::Zoom) |
| Navegação por número de página. | ✅ feito | campo de página (Msg::CampoPagina) |
| Navegação por miniaturas. | ✅ feito | painel Miniaturas (documento.rs) |
| Navegação por marcadores. | ✅ feito | painel Marcadores, clique leva à página (navegar.rs) |
| Painel de anexos. | ✅ feito | painel Anexos, salvar anexo (navegar.rs); lista também os arquivos de comentários de clipe, com a página (02/12) |
| Painel de camadas. | ✅ feito | painel Camadas (comentar.rs) |
| Painel de comentários. | ✅ feito | painel Comentários (comentar.rs) |
| Rotacionar temporariamente a visualização. | ✅ feito | Ctrl+Shift+= / Ctrl+Shift+-, botão no rodapé, desde a v0.1.9 |
| Selecionar texto. | ✅ feito | ferramenta Selecionar, ordem de leitura (selecao.rs) |
| Selecionar imagens. | 🟡 parcial | imagens só como objeto na ferramenta Editar texto |
| Copiar texto. | ✅ feito | Ctrl+C e botão direito (selecao.rs) |
| Copiar imagens. | ✅ feito | Selecionar ▸ escolher a imagem ▸ Ctrl+C copia os pixels originais (core foto_do_objeto); Copiar área para o resto |
| Copiar uma região como imagem. | ✅ feito | regiao.rs "Copiar como imagem" |
| Ler documentos em voz alta. | ✅ feito | Leitura ▸ Ler em voz alta: a voz do sistema (spd-say ou espeak-ng, say, System.Speech) lê a página atual; Parar a voz cala (pelicano voz.rs) |
| Rolagem automática. | ✅ feito | Exibir ▸ Rolagem automática (Ctrl+Shift+H; ↑/↓ mudam a velocidade, Esc para), 19/11 |
| Visualização adaptada para leitura (Reflow). | ✅ feito | Leitura ▸ Texto corrido: o texto da página em parágrafos (hífen de fim de linha some), largura limitada e letra pelo A−/A+ (pelicano tela.rs texto_corrido) |
| Modo de leitura com recursos de acessibilidade. | ✅ feito | Leitura com A−/A+ (zoom) e Página escura (cores invertidas) à mão; Ver texto mostra o texto corrido |
| Visualizar propriedades do documento. | ✅ feito | ☰ Menu ▸ Propriedades do documento (Ctrl+D), propriedades.rs |
| Visualizar fontes utilizadas. | ✅ feito | tabela de fontes do inspetor F12 (inspetor.rs) |
| Visualizar informações de segurança. | ✅ feito | janela Senha mostra cifra e restrições (core `seguranca`) |
| Visualizar assinaturas digitais. | ✅ feito | painel Assinaturas valida (assinar.rs) |
| Visualizar metadados. | ✅ feito | Propriedades (Ctrl+D) edita o Info e mostra o XMP (título, autor, aplicativo, PDF/A), avisando quando os dois divergem |


## 2. Edição de texto

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar texto. | ✅ feito | inserir_texto (core inserir.rs) |
| Editar texto existente. | ✅ feito | mantém a fonte da linha; letra que o subconjunto embutido não tem leva a linha à mesma família do computador (embutida inteira), ou à Helvetica se não houver; fora do WinAnsi é recusado |
| Excluir texto. | ✅ feito | excluir objeto (edicao.rs Obj::Excluir) |
| Substituir palavras. | ✅ feito | Ctrl+H, trocar regrava a linha (busca.rs) |
| Corrigir erros ortográficos. | ❌ falta | não há no código |
| Copiar e colar texto. | ✅ feito | Ctrl+C copia; Ctrl+V cola texto ou imagem como objeto novo (inserir.rs Ins::Colar) |
| Recortar texto. | ❌ falta | não há no código |
| Mover blocos de texto. | ✅ feito | arrastar objeto (edicao.rs Obj::Arrastou) |
| Redimensionar blocos de texto. | ❌ falta | não há no código |
| Modificar fonte. | ✅ feito | core `fontes.rs` `trocar_fonte_texto`; io `fontes.rs`; gui `tela.rs` faixa Editar ▸ Texto |
| Modificar tamanho da fonte. | ✅ feito | Tipografia no texto existente (core tipografia.rs `estilizar_texto`) |
| Modificar cor da fonte. | ✅ feito | EstiloTexto.cor no texto existente |
| Aplicar negrito. | ✅ feito | texto novo (Inserir ▸ Negrito) e linhas existentes (Editar ▸ Texto ▸ Negrito, troca a fonte) |
| Aplicar itálico. | ✅ feito | texto novo (Helvetica-Oblique) e linhas existentes (Editar ▸ Texto ▸ Itálico) |
| Aplicar sublinhado quando suportado pela formatação. | ✅ feito | texto novo: traço da largura da linha embaixo (core inserir_texto_estilo) |
| Modificar alinhamento. | ✅ feito | escolher as linhas do parágrafo e Alinhar ▸ À seleção ▸ esquerda, centro ou direita |
| Ajustar espaçamento entre caracteres. | ✅ feito | Editar ▸ Texto ▸ Mais espaço / Menos espaço (core tipografia.rs) |
| Ajustar espaçamento entre linhas. | ✅ feito | Texto ▸ Linhas mais separadas / mais juntas nas linhas escolhidas (core espacar_linhas) |
| Modificar dimensões da caixa de texto. | ❌ falta | não há no código |
| Inserir caracteres especiais. | ✅ feito | texto novo com letras fora da Helvetica (→, ≥, grego, ✓) entra com uma fonte do computador que tem todas, Type0 embutida com /ToUnicode (core inserir_texto_unicode, io fonte_que_tem) |
| Editar textos identificados por OCR. | ✅ feito | OCR troca a imagem por texto editável (ocr.rs) |
| Reorganizar texto dentro de blocos editáveis. | 🟡 parcial | Ctrl+H com “Refazer o parágrafo” refaz as linhas (core refluxo.rs); não dá para digitar dentro do bloco |
| Localizar palavras. | ✅ feito | Ctrl+F (busca.rs) |
| Substituir ocorrências de texto. | ✅ feito | Ctrl+H, trocar (busca.rs) |


## 3. Edição de imagens

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Inserir imagens. | ✅ feito | Imagem (inserir.rs inserir_imagem) |
| Remover imagens. | ✅ feito | excluir objeto de imagem (edicao.rs) |
| Substituir imagens existentes. | ✅ feito | Editar imagem ▸ Trocar por outra imagem (imagem.rs) |
| Redimensionar imagens. | ✅ feito | Editar imagem ▸ Tamanho, com proporção (imagem.rs); sem alça de arrastar |
| Mover imagens. | ✅ feito | arrastar e setas (edicao.rs) |
| Rotacionar imagens. | ✅ feito | painel Imagem ▸ Girar à esquerda/direita, 90° no centro (11/11; core editar_imagem.rs girar_imagem) |
| Recortar imagens. | ✅ feito | Editar imagem ▸ Cortar (imagem.rs) |
| Alinhar imagens. | ✅ feito | alinhar entre si e à página (inserir.rs Ins::Alinhar) |
| Ajustar a posição de objetos gráficos. | ✅ feito | mover e alinhar (edicao.rs) |
| Editar objetos rasterizados. | ✅ feito | core editar_imagem.rs (redimensionar, cortar, trocar, brilho e contraste) |
| Editar objetos vetoriais. | 🟡 parcial | desenho agrupado move e apaga (edicao.rs), sem editar o traço |
| Extrair imagens do PDF. | ✅ feito | Exportar ▸ Imagens ▸ Fotos do PDF: JPEG original ou WebP sem perda (10/11; core otimizar.rs imagens_para_extrair, io gravar_fotos); sem a máscara de transparência |
| Copiar imagens para outros documentos. | ✅ feito | Ctrl+C na imagem escolhida e Ctrl+V noutro PDF (ou programa) cola a imagem original |
| Abrir imagens em um editor externo compatível. | ❌ falta | não há no código |
| Atualizar imagens editadas externamente. | ❌ falta | não há no código |
| Alterar propriedades de objetos gráficos. | ✅ feito | core objetos.rs `estilizar_desenhos` em qualquer desenho |
| Alterar espaços de cor de objetos. | ❌ falta | não há no código |
| Alterar propriedades de renderização. | ❌ falta | não há no código |


## 4. Organização de páginas

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Inserir páginas. | ✅ feito | inserir_em_branco e inserir_pdf (paginas.rs) |
| Excluir páginas. | ✅ feito | excluir_paginas (paginas.rs) |
| Duplicar páginas. | ✅ feito | duplicar_paginas (paginas.rs) |
| Copiar páginas. | ✅ feito | Páginas ▸ Copiar páginas: guarda as escolhidas para colar aqui ou em outro PDF aberto (10/11) |
| Recortar páginas. | ✅ feito | Páginas ▸ Recortar páginas (copia e exclui; Ctrl+Z desfaz) (10/11) |
| Colar páginas. | ✅ feito | Páginas ▸ Colar páginas: depois da última escolhida (10/11; core inserir_pdf) |
| Mover páginas. | ✅ feito | mover_paginas (paginas.rs, arrastar em organizar.rs) |
| Reordenar páginas. | ✅ feito | grade de miniaturas (organizar.rs) |
| Extrair páginas. | ✅ feito | extrair (paginas.rs) |
| Extrair intervalos de páginas. | ✅ feito | ler_intervalos (paginas.rs) |
| Salvar páginas como novos PDFs. | ✅ feito | Extrair na aba Páginas |
| Separar um PDF em vários documentos. | ✅ feito | Dividir (organizar.rs partes_divisao) |
| Dividir por quantidade de páginas. | ✅ feito | Dividir "A cada N páginas" |
| Dividir por tamanho de arquivo. | ✅ feito | Dividir ▸ Por tamanho de arquivo (MB) (core divisao.rs) |
| Dividir por marcadores de nível superior. | ✅ feito | Dividir ▸ Por marcador (capítulos do sumário) (core divisao.rs) |
| Mesclar vários PDFs. | ✅ feito | Juntar arquivos (organizar.rs Pag::Juntar) |
| Combinar arquivos de formatos diferentes em um PDF. | 🟡 parcial | Juntar aceita PDF e imagens (PNG, JPG), não Word nem Excel (juntar.rs) |
| Rotacionar páginas individualmente. | ✅ feito | girar_paginas (paginas.rs) |
| Rotacionar várias páginas. | ✅ feito | girar várias (paginas.rs) |
| Recortar páginas. | ✅ feito | cortar_margens (Caixas da página) |
| Alterar limites visíveis da página. | ✅ feito | cortar_margens define a área visível |
| Definir tamanhos das páginas. | ✅ feito | padronizar_tamanho (paginas.rs) |
| Alterar numeração lógica das páginas. | ✅ feito | Páginas ▸ Numeração lógica… (10/11; core rotulos.rs); o rótulo aparece ao lado do número na barra de baixo; Ctrl+G aceita o rótulo (16/12) |
| Adicionar páginas em branco. | ✅ feito | inserir_em_branco (paginas.rs) |
| Inserir páginas provenientes de outros PDFs. | ✅ feito | inserir_pdf (paginas.rs) |
| Substituir páginas preservando determinadas informações de navegação. | ❌ falta | não há no código |
| Organizar páginas visualmente por miniaturas. | ✅ feito | miniaturas arrastáveis (organizar.rs) |


## 5. Criação de PDF

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Criar PDF em branco. | ✅ feito | criar_a4 e inserir_em_branco |
| Criar PDF a partir de documentos Word. | ❌ falta | não há no código |
| Criar PDF a partir de planilhas Excel. | ❌ falta | não há no código |
| Criar PDF a partir de apresentações PowerPoint. | ❌ falta | não há no código |
| Criar PDF a partir de imagens. | ✅ feito | Página inicial ▸ Imagens para PDF; arrastar PNG/JPG abre como PDF (juntar.rs) |
| Criar PDF a partir de arquivos de texto. | ✅ feito | Abrir um `.txt` (ou arrastar, juntar, fluxos) vira PDF A4 com o texto corrido, 19/11 |
| Criar PDF a partir de páginas HTML. | ❌ falta | não há no código |
| Criar PDF a partir da área de transferência. | ✅ feito | Arquivo ▸ Novo da área de transferência (também na tela inicial): PDF novo com a imagem ou o texto copiado |
| Criar PDF utilizando scanner. | ❌ falta | não há no código |
| Criar PDF a partir de fotografias. | ✅ feito | Imagens para PDF (uma foto por página) e Limpar caderno (core caderno.rs) |
| Criar PDF usando impressão virtual. | ❌ falta | não há no código |
| Converter múltiplos documentos em lote. | 🟡 parcial | Fluxos em lote junta pastas de fotos em PDF; Word e Excel não entram |
| Combinar arquivos durante a criação. | ✅ feito | Imagens para PDF e Juntar arquivos (PDF e imagens num só) |
| Criar documentos PDF com marcadores. | ✅ feito | Marcadores ▸ varinha: cria o sumário pelos títulos (letra 1,6× o texto = 1º nível, 1,25× = 2º), num PDF sem marcadores ; cada um leva ao ponto do título (/XYZ) (core navegacao.rs marcadores_dos_titulos) |
| Criar documentos PDF com links. | 🟡 parcial | Novo PDF + Editar ▸ Link; a conversão de outros formatos não existe |
| Criar documentos PDF com formulários. | ✅ feito | modelos de formulário A4 (core modelos.rs) |
| Criar documentos PDF com anexos. | ✅ feito | painel Anexos ▸ Anexar arquivo… e a lixeira tira um (11/11; core navegacao.rs anexar/remover_anexo) |
| Criar PDFs com configurações personalizadas de compressão. | ❌ falta | não há no código |
| Configurar qualidade de imagens durante a criação. | ❌ falta | não há no código |
| Configurar incorporação de fontes. | ❌ falta | não há no código |
| Criar documentos em formatos PDF padronizados. | 🟡 parcial | Converter ▸ PDF/A-2b ou PDF/A-3b (guarda anexos, como XML de nota); sem PDF/A-1 nem as variantes a/u (core pdfa.rs, exportar.rs) |


## 6. Conversão e exportação

| Item | Estado | Evidência / o que falta |
|---|---|---|
| PDF → DOCX. | ✅ feito | Word (.docx) via gravar_docx (io) |
| PDF → DOC. | ❌ falta | não há no código |
| PDF → XLSX. | ✅ feito | ModoPlanilha::Pagina (página inteira em grade) ou só tabelas |
| PDF → PPTX. | 🟡 parcial | Apresentação (.pptx): cada página vira um slide como imagem, sem texto editável (io pptx.rs) |
| PDF → RTF. | ❌ falta | não há no código |
| PDF → TXT. | ✅ feito | Texto puro (exportar.rs) |
| PDF → HTML. | ✅ feito | Texto puro e HTML (exportar.rs) |
| PDF → XML. | ❌ falta | não há no código |
| PDF → JPEG. | ✅ feito | Imagens JPG (exportar.rs TipoImagem) |
| PDF → PNG. | ✅ feito | Imagens PNG (exportar.rs) |
| PDF → TIFF. | ✅ feito | Imagens TIFF (io gravar_tiff) |
| PDF → outros formatos de imagem compatíveis. | ✅ feito | PNG, JPG, WebP, BMP, GIF, TIFF e SVG |
| PDF → texto acessível. | ❌ falta | texto acessível com tags não é exportado |
| PDF → imagens individuais por página. | ✅ feito | uma imagem por página (exportar.rs) |
| DOCX → PDF. | ❌ falta | não há no código |
| XLSX → PDF. | ❌ falta | não há no código |
| PPTX → PDF. | ❌ falta | não há no código |
| TXT → PDF. | ✅ feito | o mesmo do item da seção 5 (UTF-8 ou Windows-1252) |
| RTF → PDF. | ❌ falta | não há no código |
| HTML → PDF. | ❌ falta | não há no código |
| JPEG → PDF. | ✅ feito | Imagens para PDF; arrastar JPG abre como PDF (juntar.rs) |
| PNG → PDF. | ✅ feito | Imagens para PDF; arrastar PNG abre como PDF (juntar.rs) |
| TIFF → PDF. | ✅ feito | Abrir, arrastar, Imagens para PDF e Juntar; TIFF de várias páginas vira uma página cada (io paginas_tiff) |
| Documentos digitalizados → PDF. | ✅ feito | scan em PNG/JPG vira PDF (Imagens para PDF) e o OCR torna pesquisável |
| Converter vários arquivos em lote. | ✅ feito | Fluxos em lote: saída PDF, Word, planilha ou PNG (fluxos.rs Modo) |
| Preservar imagens na conversão. | ✅ feito | imagens levadas ao docx (io lib.rs) |
| Preservar tabelas quando possível. | 🟡 parcial | tabelas (tabelas.rs, tabela.rs) |
| Preservar fontes e formatação. | 🟡 parcial | negrito, tamanho e centro (fluxo.rs) |
| Preservar hiperlinks. | ❌ falta | não há no código |
| Configurar resolução das imagens exportadas. | ✅ feito | resolução (Dpi em exportar.rs) |
| Selecionar páginas para exportação. | ✅ feito | Todas, Só a atual ou Escolher (1-3, 5) |
| Exportar apenas determinadas imagens. | 🟡 parcial | Exportar ▸ Fotos do PDF com intervalo de páginas, ou uma só com Ctrl+C na imagem escolhida (pixels originais); sem escolher numa lista |
| Converter imagens digitalizadas em documentos editáveis. | ✅ feito | OCR troca a imagem por texto; tabelas por OCR |


## 7. Compressão e otimização de PDF

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Compactação JPEG. | ✅ feito | reamostrar_jpeg e qualidade (otimizar.rs) |
| Compactação JPEG2000. | ❌ falta | não há no código |
| Compactação ZIP/Flate. | ✅ feito | zopfli e compressão de streams (otimizar.rs) |
| Compactação CCITT Group 4. | ❌ falta | não há no código |
| Compactação JBIG2 sem perdas. | ❌ falta | não há no código |
| Compactação JBIG2 com perdas. | ❌ falta | não há no código |
| Redução de resolução (*downsampling*). | ✅ feito | reamostrar por DPI (otimizar.rs) |
| Configurar DPI. | ✅ feito | DPI (Comprimir, proteger.rs) |
| Compressão separada para imagens coloridas. | ❌ falta | não há no código |
| Compressão separada para imagens em tons de cinza. | ❌ falta | não há no código |
| Compressão separada para imagens monocromáticas. | ❌ falta | não há no código |
| Configurar qualidade de compressão. | ✅ feito | qualidade 1-100 (otimizar.rs) |
| Selecionar métodos de amostragem. | ❌ falta | não há no código |
| Remover fontes incorporadas quando permitido e apropriado. | ❌ falta | não há no código |
| Criar subconjuntos de fontes. | ❌ falta | não há no código |
| Otimizar informações de fontes. | ❌ falta | não há no código |
| Remover objetos desnecessários. | ✅ feito | Comprimir ▸ limpar: miniaturas, dados privados de editor (PieceInfo em qualquer objeto), imagens alternativas, captura web, links quebrados; scripts, anexos e camadas ocultas em Limpar e sanitizar |
| Remover miniaturas incorporadas. | ✅ feito | miniaturas (otimizar.rs limpar) |
| Remover índices de pesquisa. | ❌ falta | não há no código |
| Remover objetos não referenciados. | ✅ feito | prune_objects em serializar (lib.rs) |
| Descartar destinos nomeados sem uso. | ❌ falta | não há no código |
| Remover links inválidos. | ✅ feito | Comprimir ▸ limpeza (core navegacao.rs tirar_destinos_quebrados) |
| Remover marcadores inválidos. | ✅ feito | Comprimir ▸ limpeza; só marcador sem filhos (core navegacao.rs) |
| Otimizar fluxos de conteúdo. | ✅ feito | zopfli (otimizar.rs) |
| Comprimir fluxos não compactados. | ✅ feito | streams não compactados (otimizar.rs) |
| Substituir compressão LZW por Flate quando apropriado. | ✅ feito | Comprimir e PDF/A regravam todo fluxo LZW em Flate, sem perda (core otimizar.rs lzw_para_flate) |
| Otimizar representações internas dos objetos PDF. | ✅ feito | object streams e xref streams (otimizar.rs) |
| Achatar transparências. | ❌ falta | não há no código |
| Achatar campos de formulário. | ✅ feito | Comentar ▸ Achatar (core achatamento.rs) |
| Achatar camadas. | ❌ falta | não há no código |
| Remover comentários. | ✅ feito | Limpar e sanitizar ▸ Comentários (core sanitizar.rs) |
| Remover anexos. | ✅ feito | Remover anexos (proteger.rs) |
| Remover metadados. | ✅ feito | limpar_metadados (documento.rs) |
| Remover dados privados de aplicativos. | ✅ feito | PieceInfo em limpar (otimizar.rs) |
| Remover conteúdo de camadas ocultas. | ✅ feito | Limpar e sanitizar ▸ Camadas ocultas (core sanitizar.rs) |
| Remover multimídia. | ✅ feito | Limpar e sanitizar ▸ Anexos tira vídeo, som, 3D e RichMedia (19/11) |
| Otimizar para visualização rápida na web (*Fast Web View*). | ✅ feito | Converter ▸ Para a web (core linearizar.rs) |
| Processar vários PDFs em lote. | ✅ feito | Fluxos em lote, modelo “Comprimir vários PDFs” (fluxos.rs) |
| Analisar o espaço utilizado por cada categoria de objeto. | ✅ feito | peso por imagens, fontes e resto (otimizar.rs peso) |
| Exibir relatório de uso de espaço. | ✅ feito | "Onde está o peso" no Comprimir (imagens, fontes, resto) |
| Salvar perfis de otimização. | ❌ falta | não há no código |


## 8. OCR e digitalização

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Digitalizar documentos. | ❌ falta | não há no código |
| Importar documentos digitalizados. | ✅ feito | Imagens para PDF e arrastar PNG/JPG para a janela (juntar.rs) |
| Reconhecer texto em imagens. | ✅ feito | PP-OCR embutido (featherpdf-ocr) |
| Reconhecer texto em páginas PDF. | ✅ feito | lê páginas do PDF (ocr.rs) |
| OCR de múltiplas páginas. | ✅ feito | Todas, só a atual ou só as sem texto (ocr.rs) |
| OCR de intervalos selecionados. | ✅ feito | páginas escolhidas (ocr.rs) |
| Selecionar idioma do OCR. | ❌ falta | só o modelo latino embutido (português, inglês, espanhol…); outras línguas e escritas saíram com o download dos modelos (10/11) |
| Criar PDF pesquisável. | ✅ feito | camada de texto invisível (ocr.rs, inserir_camada_ocr) |
| Criar PDF com texto reconhecido sobre a imagem original. | ✅ feito | texto por trás da imagem original (ocr.rs) |
| Criar PDF editável após reconhecimento. | 🟡 parcial | texto por linha (Editar texto), não por parágrafo |
| Corrigir problemas de reconhecimento. | ✅ feito | conferir e corrigir antes de aplicar (ocr.rs) |
| Melhorar nitidez do texto. | ❌ falta | não há no código |
| Remover ruídos de digitalização. | ✅ feito | Converter ▸ Tirar pontinhos e bloco dos Fluxos: mancha pequena e isolada vira papel; ponto final e pingo do i ficam (io tirar_pontinhos_jpeg) |
| Corrigir inclinação das páginas (*deskew*). | ✅ feito | Converter ▸ Endireitar, OCR ▸ Endireitar página torta e bloco dos Fluxos: mede o ângulo das linhas no scan (perfil de projeção, ±6°) e gira o conteúdo com a camada de texto (core endireitar, io inclinacao); scan CCITT fica de fora |
| Remover padrões de retícula (*descreen*). | ❌ falta | não há no código |
| Remover ou suavizar fundos irregulares. | 🟡 parcial | Limpar o fundo (ocr.rs, core tarja.rs) |
| Melhorar fotografias de documentos. | ✅ feito | Limpar caderno tira sombra, pauta e quadriculado da foto (core caderno.rs) |
| Corrigir perspectiva de imagens capturadas por câmera. | ❌ falta | não há no código |
| Ajustar qualidade da digitalização. | ❌ falta | não há no código |
| Configurar compressão de páginas digitalizadas. | ✅ feito | Comprimir: nível (Leve, Equilibrado, Máximo) e chave própria do scan (páginas escaneadas sem cor em tons de cinza); bloco Comprimir no fluxo |
| Configurar resolução do documento digitalizado. | ❌ falta | não há no código |
| Criar PDF/A durante o fluxo de digitalização. | ✅ feito | Fluxos em lote: blocos OCR e Converter para PDF/A (modelo “Arquivo de contratos”) |


## 9. Comentários e anotações

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar comentários. | ✅ feito | Nota (comentar.rs, anotacoes.rs) |
| Adicionar notas adesivas. | ✅ feito | nota adesiva (anotacoes.rs) |
| Destacar texto. | ✅ feito | Destacar (comentar.rs) |
| Sublinhar texto. | ✅ feito | Sublinhar (comentar.rs) |
| Riscar texto. | ✅ feito | Riscar (comentar.rs) |
| Marcar texto para substituição. | ✅ feito | Comentar ▸ Substituir (core revisao.rs, riscado + Caret) |
| Marcar texto para exclusão. | ✅ feito | Comentar ▸ Riscar (comentar.rs) |
| Inserir sugestões de texto. | ✅ feito | Comentar ▸ Inserir: clique entre as palavras e o texto sugerido entra como sinal ^ (Caret), sem riscar nada |
| Adicionar caixas de texto. | ✅ feito | Caixa de texto (comentar.rs) |
| Adicionar balões explicativos. | ❌ falta | não há no código |
| Desenhar livremente. | ✅ feito | desenho à mão (comentar.rs, anotacoes.rs) |
| Utilizar lápis. | ✅ feito | Comentar ▸ Desenhar é o lápis do Acrobat (/Ink à mão livre), com cor e espessura (Fino/Médio/Grosso) |
| Utilizar borracha nas marcações. | ❌ falta | não há no código |
| Desenhar linhas. | ✅ feito | Comentar ▸ Linha: comentário /Line (core AnotacaoNova::Forma) |
| Desenhar setas. | ✅ feito | Comentar ▸ Seta: /Line com ponta /OpenArrow |
| Desenhar retângulos. | ✅ feito | Comentar ▸ Retângulo: comentário /Square |
| Desenhar círculos. | ✅ feito | Comentar ▸ Elipse: comentário /Circle |
| Desenhar polígonos. | ✅ feito | Comentar ▸ Polígono: clique nos cantos, comentário /Polygon (core AnotacaoNova::Poligono) |
| Desenhar linhas poligonais. | ✅ feito | Comentar ▸ Polilinha: comentário /PolyLine |
| Desenhar nuvens de revisão. | ✅ feito | Comentar (ou Medir) ▸ Nuvem: comentário /Polygon com borda de nuvem (/BE /S /C), como o do Acrobat |
| Alterar cores das anotações. | ✅ feito | Comentários ▸ cartão do comentário: 5 cores, também depois de desenhado (core definir_cor) |
| Alterar espessura das linhas. | ✅ feito | escolhida antes de desenhar e, no desenho à mão já feito, Fino / Médio / Grosso no cartão |
| Alterar opacidade. | ✅ feito | painel Comentários: 100%, 70% ou 40% em cada comentário (/CA) (10/11; core revisao.rs definir_opacidade) |
| Adicionar carimbos. | ✅ feito | Carimbo (comentar.rs, cor_do_carimbo) |
| Criar carimbos personalizados. | ✅ feito | Carimbo: texto próprio ou imagem PNG/JPG (comentar.rs) |
| Criar carimbos dinâmicos. | ✅ feito | Carimbo com linha de baixo “Nome e data” ou “Só a data” (comentar.rs) |
| Inserir anexos como comentários. | ✅ feito | Comentar ▸ Anexo: clipe (/FileAttachment com aparência própria) no canto da página atual; o arquivo aparece no painel Anexos (core anexar_em_comentario) |
| Adicionar comentários a vídeos. | ❌ falta | não há no código |
| Responder comentários. | ✅ feito | painel Comentários ▸ Responder (/IRT, core revisao.rs) |
| Editar comentários. | ✅ feito | painel Comentários ▸ Editar (`DocumentoPdf::editar_comentario`; a caixa de texto redesenha o texto novo) |
| Excluir comentários. | ✅ feito | apagar_anotacao (anotacoes.rs) |
| Agrupar comentários. | ❌ falta | não há no código |
| Desagrupar comentários. | ❌ falta | não há no código |
| Filtrar comentários. | ✅ feito | painel Comentários: filtro por texto, autor ou tipo (revisao.rs) |
| Pesquisar comentários. | ✅ feito | filtro do painel Comentários procura no texto (revisao.rs) |
| Marcar comentários como resolvidos. | ✅ feito | estado de revisão aceito, rejeitado ou concluído (core revisao.rs) |
| Marcar comentários como não lidos. | ❌ falta | não há no código |
| Reagir a comentários. | ❌ falta | não há no código |
| Exportar informações de revisão. | ✅ feito | painel Comentários ▸ CSV ou Para o FeatherSheet (revisao.rs) |
| Imprimir resumo dos comentários. | ✅ feito | painel Comentários ▸ Resumo PDF… (`revisao::resumo`, 19/11) |


## 10. Formulários PDF

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Criar formulários do zero. | ✅ feito | criar campo novo arrastando (formularios.rs) |
| Converter documentos existentes em formulários. | ✅ feito | core formularios.rs `detectar_campos` + `criar_campo` |
| Reconhecer automaticamente campos. | ✅ feito | acha ____, traços e quadradinhos com rótulo |
| Adicionar campos de texto. | ✅ feito | TipoCampo::Texto (core formularios.rs) |
| Adicionar campos numéricos. | ✅ feito | core regras.rs Regra::Numero e Moeda |
| Adicionar campos de data. | ✅ feito | campo de data com calendário (formularios.rs) |
| Adicionar caixas de seleção. | ✅ feito | TipoCampo::Caixa |
| Adicionar botões de opção (radio). | ✅ feito | TipoCampo::Opcao |
| Adicionar listas suspensas. | ✅ feito | CampoNovo::Lista com FF_COMBO |
| Adicionar caixas de lista. | ✅ feito | Formulários ▸ Caixa de lista: opções à vista, a escolhida realçada; preencher uma do Acrobat mantém as opções (core aparencia_lista) |
| Adicionar botões de ação. | ✅ feito | Formulários ▸ Botão: Limpar formulário ou Imprimir, também no Acrobat (core CampoNovo::Botao) |
| Adicionar campos de assinatura. | ✅ feito | Novo::Assinatura (/FT /Sig) |
| Adicionar campos de código de barras. | ❌ falta | não há no código |
| Copiar campos. | ✅ feito | Regras e Tab ▸ Duplicar: cópia vazia logo abaixo, com nome novo e aparência própria (core duplicar_campo); Excluir tira o campo |
| Mover campos. | ✅ feito | Regras e Tab ▸ setas empurram o campo escolhido 1 mm (core formularios.rs mover_campo) |
| Redimensionar campos. | ❌ falta | não há no código |
| Alinhar campos. | ❌ falta | não há no código |
| Definir ordem de navegação entre campos. | ✅ feito | Regras e Tab ▸ ordem do Tab (core regras.rs) |
| Definir campos obrigatórios. | ✅ feito | Regras e Tab ▸ Comportamento; o painel lista os obrigatórios vazios (10/11, core formularios.rs) |
| Definir campos somente leitura. | ✅ feito | Regras e Tab ▸ Comportamento; o app recusa digitar nele (10/11) |
| Configurar valores padrão. | ✅ feito | Regras e Tab ▸ Valor padrão (/DV); Limpar campos volta a ele (10/11) |
| Definir formato de números. | ✅ feito | Regras e Tab ▸ Número (core regras.rs) |
| Definir formato de datas. | ✅ feito | data digitada lida e regravada no formato AFDate do campo, desde a v0.1.9 |
| Definir formato de moedas. | ✅ feito | Regras e Tab ▸ Moeda (core regras.rs) |
| Definir formatos personalizados. | ✅ feito | Regras e Tab ▸ Validação ▸ Máscara (9 número, A letra, O letra ou número, X qualquer), conferida no FeatherPDF e como AFSpecial_KeystrokeEx no Acrobat |
| Aplicar máscaras de entrada. | ✅ feito | máscara de CPF, CNPJ, CEP e telefone (core regras.rs) |
| Validar informações. | ✅ feito | Validar e calcular, com dígito verificador (core regras.rs) |
| Configurar cálculos automáticos. | ✅ feito | soma, média, produto, menor, maior e fórmula (core regras.rs) |
| Configurar scripts JavaScript. | ❌ falta | não há no código |
| Exibir e ocultar campos. | ❌ falta | não há no código |
| Configurar eventos dos campos. | ❌ falta | não há no código |
| Definir aparência dos controles. | ❌ falta | não há no código |
| Configurar botões para limpar formulário. | ✅ feito | Limpar (formularios.rs, limpar_campos) |
| Configurar ações de abertura de arquivos ou links. | ❌ falta | não há no código |
| Preencher formulários interativos. | ✅ feito | preencher na própria página (formularios.rs, preencher) |
| Preencher formulários não interativos. | ✅ feito | detectar e criar campo, ou texto livre; Preencher e assinar ▸ Marcas rápidas (✓ ✗ • e a data de hoje, um clique por caixa) |
| Preenchimento automático de informações. | ❌ falta | não há no código |
| Salvar informações preenchidas. | ✅ feito | Salvar |
| Imprimir formulários. | ✅ feito | Imprimir (Ctrl+P) ▸ Formulário: página inteira ou só os campos (para o formulário já impresso), também na prévia (core so_os_campos) |
| Consolidar respostas. | 🟡 parcial | Pasta de fichas, uma linha por arquivo (formularios.rs ler_pasta), sem painel de respostas |
| Exportar dados de formulários. | ✅ feito | Para o FeatherSheet (formularios.rs para_sheet) |
| Importar dados de formulários. | ✅ feito | Importar dados JSON, XFDF ou CSV (core dados_form.rs, form_dados.rs) |


## 11. Assinaturas eletrônicas e digitais

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar assinatura desenhada. | ✅ feito | rubrica.rs (desenhada, digitada, tirada de imagem, guardadas) |
| Adicionar assinatura digitada. | ✅ feito | rubrica.rs (desenhada, digitada, tirada de imagem, guardadas) |
| Adicionar assinatura por imagem. | ✅ feito | rubrica.rs (desenhada, digitada, tirada de imagem, guardadas) |
| Salvar assinaturas para reutilização. | ✅ feito | rubrica.rs (desenhada, digitada, tirada de imagem, guardadas) |
| Posicionar assinaturas. | ✅ feito | posicionar ao clicar (inserir.rs) |
| Redimensionar assinaturas. | ✅ feito | assinatura é imagem: painel Imagem muda o tamanho |
| Preencher documentos antes da assinatura. | ✅ feito | Preencher e assinar (faixa Formulários) |
| Adicionar iniciais. | ✅ feito | Preencher e assinar ▸ Rubricar todas as páginas: a assinatura em 2,5 cm no canto de baixo à direita de cada página |
| Assinar documentos com certificado digital. | ✅ feito | PAdES com A1 .pfx/.p12 (core assinatura.rs, assinar.rs) |
| Utilizar identificações digitais. | 🟡 parcial | só certificado A1 de arquivo, sem gerenciador |
| Criar identificações digitais autoassinadas. | ❌ falta | não há no código |
| Importar certificados. | 🟡 parcial | importa um .pfx pela janela (assinar.rs) |
| Gerenciar certificados. | ❌ falta | não há no código |
| Verificar certificados. | 🟡 parcial | titular, emissor, período de validade e aviso de vencido, também nas assinaturas do documento (core assinatura.rs); sem conferir a cadeia até a raiz |
| Adicionar carimbo de tempo. | ❌ falta | não há no código |
| Validar assinaturas. | ✅ feito | verificar_assinaturas (core assinatura.rs, Validar) |
| Verificar integridade do documento. | ✅ feito | conferência de integridade (core assinatura.rs) |
| Certificar documentos. | ❌ falta | não há certificação (DocMDP) |
| Criar assinaturas digitais visíveis. | ✅ feito | assinatura visível (assinar.rs Visivel) |
| Criar assinaturas digitais invisíveis. | ✅ feito | assinatura invisível (desligar o visível) |
| Permitir múltiplas assinaturas digitais. | ✅ feito | teste com duas assinaturas válidas (core assinatura.rs) |
| Configurar permissões após certificação. | ❌ falta | não há no código |
| Inspecionar alterações posteriores à assinatura. | ✅ feito | `cobre_tudo` e painel Versões |
| Comparar versões assinadas. | ✅ feito | Versões ▸ Comparar: a versão assinada contra o documento aberto, no painel Comparar (texto e Sobrepor) |
| Incorporar informações de validação de longo prazo. | ❌ falta | não há no código |


## 12. Segurança e proteção de documentos

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Proteger PDF com senha de abertura. | ✅ feito | senha de abertura (otimizar.rs senha_abrir) |
| Proteger permissões com senha. | ✅ feito | senha de permissões (otimizar.rs limitar) |
| Alterar senhas. | ✅ feito | Proteger ▸ Senha num PDF que já tem: grava com a nova (a antiga deixa de abrir) ou Tirar a senha (core protegido, testado) |
| Remover proteção mediante autorização. | ✅ feito | Proteger ▸ Senha ▸ Tirar a senha, com o PDF aberto pela senha (proteger.rs) |
| Criptografar documentos. | ✅ feito | AES-256 (otimizar.rs aes256) |
| Criptografar com certificados digitais. | ❌ falta | não há no código |
| Restringir impressão. | ✅ feito | Permissoes::imprimir |
| Restringir modificações. | ✅ feito | Permissoes::editar |
| Restringir cópia de conteúdo. | ✅ feito | Permissoes::copiar |
| Restringir extração. | ✅ feito | Proteger ▸ Senha: bloquear Copiar e, à parte, o texto para leitor de tela (ligado por padrão) |
| Gerenciar permissões de acesso. | ✅ feito | Proteger ▸ Senha: imprimir (e em alta qualidade), copiar, preencher, comentar, editar o conteúdo e montar páginas, cada uma à parte; leitor de tela sempre liberado |
| Criar políticas de segurança. | ❌ falta | não há no código |
| Aplicar políticas de segurança existentes. | ❌ falta | não há no código |
| Ocultar informações para posterior remoção definitiva (*redaction*). | ✅ feito | Marcar área e Buscar e tarjar (tarja.rs) |
| Remover permanentemente textos confidenciais. | ✅ feito | apaga o texto debaixo da marca (core tarja.rs) |
| Remover permanentemente imagens confidenciais. | ✅ feito | apaga os pixels debaixo da marca (core tarja.rs ApagarPixels) |
| Procurar informações sensíveis. | ✅ feito | padrões CPF, CNPJ, e-mail, telefone, CEP (core tarja.rs Padrao) |
| Remover ocorrências de palavras específicas. | ✅ feito | busca de palavra (tarja.rs) |
| Remover padrões identificáveis. | ✅ feito | padrões (tarja.rs) |
| Configurar a aparência das tarjas de remoção. | ✅ feito | Tarja ▸ Cor da tarja (preta, branca, cinza) e texto por cima, que fica branco ou preto conforme a cor |
| Utilizar códigos de classificação nas remoções. | ✅ feito | Tarja ▸ Código: Dado pessoal, Confidencial ou Sigiloso (no idioma da tela) sobre a tarja; o texto segue livre |
| Remover informações ocultas. | ✅ feito | Limpar e sanitizar: metadados, histórico, anexos, JavaScript, camadas ocultas e links (sanitizar.rs) |
| Remover metadados confidenciais. | ✅ feito | limpar_metadados (documento.rs) |
| Remover comentários e anexos sensíveis. | ✅ feito | Sanitizar: anexos e, se marcado, comentários |
| Remover conteúdo de camadas ocultas. | ✅ feito | Limpar e sanitizar ▸ Camadas ocultas (core sanitizar.rs) |
| Sanitizar documentos antes do compartilhamento. | ✅ feito | Proteger ▸ Limpar e sanitizar, oito opções (sanitizar.rs) |
| Abrir documentos em modo protegido. | ❌ falta | não há no código |
| Isolar documentos não confiáveis. | ❌ falta | não há no código |
| Controlar execução de JavaScript. | ❌ falta | não há no código |
| Controlar abertura de links externos. | ✅ feito | Configurações ▸ Documentos ▸ Links de sites: desligado, o clique só mostra o endereço (10/11) |
| Controlar abertura de anexos. | 🟡 parcial | regra fixa: anexo PDF abre numa aba nova, outros tipos só Salvar… (podem ser programas); sem lista de tipos permitidos (pelicano navegar.rs) |
| Configurar locais confiáveis. | ❌ falta | não há no código |
| Gerenciar certificados confiáveis. | ❌ falta | não há no código |


## 13. Hiperlinks, marcadores e navegação

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar hiperlinks. | ✅ feito | inserir_link (core inserir.rs, Editar > Link) |
| Editar hiperlinks. | ✅ feito | painel Links da página: trocar o destino (página ou endereço) (10/11; core navegacao.rs trocar_destino_link) |
| Excluir hiperlinks. | ✅ feito | painel Links da página apaga um link; Limpar e sanitizar tira todos (10/11) |
| Criar links para páginas internas. | ✅ feito | Destino::Pagina (core inserir.rs) |
| Criar links para páginas externas. | ✅ feito | Destino::Endereco (core inserir.rs) |
| Criar links para arquivos. | ✅ feito | Inserir ▸ Link: "outro.pdf#3" ou o botão de pasta; grava /GoToR com caminho relativo à pasta do PDF; clicar abre o PDF no app, na página (só PDF, nunca programa) (30/11) |
| Criar links para endereços de email. | ✅ feito | e-mail digitado vira mailto: (core inserir.rs) |
| Modificar a aparência dos links. | ✅ feito | painel Links ▸ lápis: contorno nenhum, cheio, tracejado ou sublinhado, em 5 cores; grava /Border, /BS, /C e a aparência /AP (core navegacao.rs trocar_borda_link) (30/11) |
| Redimensionar áreas clicáveis. | ✅ feito | painel Links ▸ lápis ▸ Redesenhar a área clicável: arrasta a área nova na página; o contorno acompanha (core trocar_caixa_link) (30/11) |
| Criar destinos nomeados. | ✅ feito | painel Links ▸ Destinos nomeados: nome + na página atual (core navegacao.rs criar_destino_nomeado; grava na árvore /Names /Dests) (30/11) |
| Gerenciar destinos nomeados. | ✅ feito | lista em ordem de nome (catálogo /Dests antigo + árvore), clique vai à página, levar à página atual, apagar; links pelo nome acompanham (30/11) |
| Criar marcadores (*bookmarks*). | ✅ feito | painel Marcadores, botão + na página atual, depois do escolhido (10/11; core navegacao.rs) |
| Editar marcadores. | ✅ feito | painel Marcadores, Renomear (10/11) |
| Excluir marcadores. | ✅ feito | painel Marcadores, Excluir (com os de dentro) (10/11) |
| Criar marcadores hierárquicos. | ✅ feito | painel Marcadores: novo dentro do escolhido e recuar/tirar de dentro (10/11) |
| Reorganizar marcadores. | ✅ feito | painel Marcadores: subir, descer, pôr dentro e tirar de dentro (10/11; core navegacao.rs mover_marcador) |
| Associar marcadores a páginas. | ✅ feito | o novo vai para a página atual; o botão do elo faz o escolhido levar à página atual (10/11) |
| Associar marcadores a ações. | ❌ falta | não há no código |
| Configurar ampliação ao seguir marcadores. | ❌ falta | não há no código |
| Adicionar ações a elementos de navegação. | ❌ falta | não há no código |
| Criar navegação entre documentos. | ✅ feito | links /GoToR entre PDFs (Inserir ▸ Link para outro PDF; painel Links mostra e edita "arquivo#página" ou "arquivo#destino nomeado") (30/11) |


## 14. Camadas PDF

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Visualizar camadas existentes. | ✅ feito | camadas() e painel Camadas (core anotacoes.rs, comentar.rs) |
| Importar arquivos como camadas. | ❌ falta | não há no código |
| Criar uma camada a partir de um arquivo importado. | ❌ falta | não há no código |
| Renomear camadas. | ✅ feito | painel Camadas ▸ renomear (core camadas.rs) |
| Reorganizar camadas. | ✅ feito | painel Camadas, setas sobem e descem (10/11; core camadas.rs mover_camada); camada dentro de grupo fica no lugar |
| Mostrar camadas. | ✅ feito | mostrar_camada (anotacoes.rs) |
| Ocultar camadas. | ✅ feito | mostrar_camada, ocultar (anotacoes.rs) |
| Configurar visibilidade inicial. | ✅ feito | ligar ou desligar no painel Camadas grava como o PDF abre (comentar.rs) |
| Configurar visibilidade para impressão. | ✅ feito | painel Camadas: Só na tela ou Só na impressão (core camadas.rs) |
| Configurar visibilidade para exportação. | ❌ falta | não há no código |
| Alterar propriedades das camadas. | ✅ feito | painel Camadas: travar, quando aparece e faixa de zoom (core camadas.rs) |
| Gerenciar grupos de camadas. | ❌ falta | não há no código |
| Mesclar camadas. | ✅ feito | painel Camadas ▸ Juntar camadas: o conteúdo de uma passa para a outra (10/11; core camadas.rs mesclar_camada) |
| Achatar camadas (*flatten*). | ❌ falta | não há no código |
| Vincular camadas a marcadores. | ❌ falta | não há no código |
| Vincular camadas a ações. | ❌ falta | não há no código |
| Importar conteúdo para camadas existentes. | ❌ falta | não há no código |
| Preservar camadas ao combinar PDFs compatíveis. | ❌ falta | não há no código |


## 15. Cabeçalhos, rodapés, marcas d'água e numeração

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar cabeçalho. | ✅ feito | Páginas ▸ Cabeçalho e rodapé, três lugares (marcas.rs) |
| Adicionar rodapé. | ✅ feito | Páginas ▸ Cabeçalho e rodapé, três lugares (marcas.rs) |
| Editar cabeçalho. | ✅ feito | o painel abre com o texto do arquivo (com os campos) e Aplicar troca o anterior (10/11, core marcas.rs) |
| Editar rodapé. | ✅ feito | o painel abre com o texto do arquivo (com os campos) e Aplicar troca o anterior (10/11, core marcas.rs) |
| Remover cabeçalhos. | ✅ feito | botão Remover no painel (10/11), só o que o FeatherPDF escreveu (core marcas.rs tirar_cabecalho_rodape) |
| Remover rodapés. | ✅ feito | botão Remover no painel (10/11), só o que o FeatherPDF escreveu (core marcas.rs tirar_cabecalho_rodape) |
| Inserir data. | ✅ feito | campo {data} no cabeçalho e rodapé (core marcas.rs) |
| Inserir números de página. | ✅ feito | Números de página (organizar.rs Dialogos::Numeros, paginas.rs numerar) |
| Aplicar cabeçalhos somente a páginas selecionadas. | ✅ feito | campo de páginas (1-3, 5) no painel (marcas.rs) |
| Aplicar configurações a vários documentos. | ✅ feito | Fluxos em lote, bloco Cabeçalho e rodapé |
| Adicionar marca d'água de texto. | ✅ feito | Páginas ▸ Marca d'água (core marcas.rs) |
| Adicionar marca d'água de imagem. | ✅ feito | Marca d'água ▸ Imagem: PNG ou JPEG no meio da página, em pé, largura em % e opacidade, por cima ou atrás; Remover tira (core marca_imagem, 02/12) |
| Ajustar opacidade. | ✅ feito | Marca d'água ▸ Opacidade (marcas.rs) |
| Ajustar tamanho. | ✅ feito | Marca d'água ▸ Tamanho (pt) (marcas.rs) |
| Ajustar rotação. | ✅ feito | Marca d'água ▸ ângulo (marcas.rs) |
| Configurar posicionamento. | ❌ falta | não há no código |
| Colocar marca d'água à frente do conteúdo. | ✅ feito | sempre por cima do conteúdo (core marcas.rs) |
| Colocar marca d'água atrás do conteúdo. | ✅ feito | Marca d'água ▸ Atrás do conteúdo: entra antes do conteúdo da página (depois do fundo, se houver); Remover tira as duas formas (core marcas.rs, 02/12) |
| Atualizar marca d'água. | ✅ feito | aplicar de novo substitui a marca do mesmo tipo nas páginas escolhidas (texto troca texto, imagem troca imagem) (core marcas.rs) |
| Remover marca d'água. | ✅ feito | Marca d'água ▸ Remover: tira a que o FeatherPDF pôs (nas páginas escolhidas) e a camada dela quando sai de todas |
| Aplicar marcas d'água em lote. | ✅ feito | Fluxos em lote, bloco Marca d'água |
| Adicionar numeração Bates. | ✅ feito | Páginas ▸ Numeração Bates… (core paginas.rs numerar_bates) |
| Configurar numeração sequencial. | ✅ feito | Bates: primeiro número e algarismos (organizar.rs) |
| Configurar prefixos. | ✅ feito | Bates: prefixo (organizar.rs) |
| Configurar sufixos. | ✅ feito | Numeração Bates… ▸ Sufixo (PROC-000001-A), também na prévia e no Remover (02/12) |
| Aplicar numeração a múltiplos documentos. | ✅ feito | Fluxos em lote ▸ Numeração Bates: cada arquivo da pasta continua do número em que o anterior parou |
| Remover numeração Bates. | ✅ feito | Numeração Bates… ▸ Remover numeração Bates: tira só o Bates (marca %FPbates), o número de página fica; Bates de antes de 02/12/2026 não é reconhecido (core tirar_bates) |
| Pesquisar documentos numerados. | ❌ falta | não há no código |
| Adicionar fundo colorido. | ✅ feito | Páginas ▸ Fundo: cor clara por baixo do conteúdo (core marcas.rs fundo) (02/12) |
| Adicionar fundo de imagem. | 🟡 parcial | Marca d'água ▸ Imagem com Atrás do conteúdo, largura 100% e opacidade 100% faz o papel (centrada, sem esticar até as bordas); sem opção própria no Fundo |
| Atualizar fundos. | ✅ feito | aplicar de novo troca a cor do fundo (02/12) |
| Remover fundos. | ✅ feito | Páginas ▸ Fundo ▸ Remover tira o fundo que o FeatherPDF pôs (core tirar_fundo) (02/12) |
| Aplicar fundos a intervalos de páginas. | ✅ feito | o painel Fundo aceita intervalo (1-3, 5) (02/12) |


## 16. Acessibilidade

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Verificar acessibilidade. | ✅ feito | Otimizar ▸ Acessibilidade (preflight "Leitor de tela"): tags, idioma, título, texto de verdade, texto alternativo das figuras, descrição de campos e links, ordem de tabulação, marcadores (core acessibilidade.rs) (30/11) |
| Gerar relatório de acessibilidade. | ✅ feito | painel com as páginas de cada problema e Salvar relatório (.txt, no idioma da interface) |
| Identificar problemas estruturais. | ✅ feito | Acessibilidade lista os problemas com as páginas; Salvar relatório grava em texto (preflight.rs) |
| Criar tags automaticamente. | 🟡 parcial | Acessibilidade ▸ Criar tags: texto vira /P, títulos (letra maior) H1/H2, imagem /Figure, campo /Form e listas (•, –, 1.) em /L ▸ /LI, na ordem do conteúdo (core criar_tags); o começo do bloco é lido pela fonte (/ToUnicode), então vale também para Type0; sem tabelas |
| Editar tags. | ❌ falta | não há no código |
| Definir ordem de leitura. | 🟡 parcial | Criar tags usa a ordem do conteúdo; não dá para reordenar à mão |
| Corrigir ordem de leitura. | ❌ falta | não há no código |
| Marcar títulos e parágrafos. | ✅ feito | Acessibilidade ▸ Criar tags: parágrafos (P) e títulos H1/H2 pelo tamanho da letra, na ordem de leitura (core acessibilidade.rs) |
| Identificar listas. | ✅ feito | Criar tags reconhece itens com marcador ou número e monta L ▸ LI ▸ Lbl/LBody (core acessibilidade.rs item_de_lista) |
| Identificar tabelas. | 🟡 parcial | tabelas detectadas para converter (core tabelas.rs), sem marcar tabelas no PDF |
| Corrigir estruturas de tabelas. | ❌ falta | não há no código |
| Adicionar textos alternativos a imagens. | ✅ feito | Acessibilidade ▸ Texto alternativo das figuras: descreve uma por uma, com o botão para a página (core descrever_figura) |
| Configurar idioma do documento. | ✅ feito | Acessibilidade ▸ Idioma do documento ▸ Definir o idioma (/Lang) |
| Configurar idioma de trechos específicos. | ❌ falta | não há no código |
| Criar links acessíveis. | ✅ feito | Acessibilidade ▸ Descrever os links pelo destino (/Contents: "Vai para a página 3", "Abre https://…") |
| Criar formulários acessíveis. | ✅ feito | descrição dos campos, ordem do Tab e Criar tags põe cada campo como /Form (OBJR + StructParent) na ordem de leitura |
| Adicionar descrições aos campos. | ✅ feito | Acessibilidade ▸ Descrição dos campos: um por um, com o nome interno e a página (/TU) |
| Definir ordem de navegação pelo teclado. | ✅ feito | Acessibilidade ▸ Tab pela estrutura (/Tabs /S); ordem dos campos em Regras e Tab |
| Suportar leitores de tela. | ❌ falta | não há no código |
| Oferecer leitura em voz alta. | ✅ feito | o mesmo de "Ler documentos em voz alta": Leitura ▸ Ler em voz alta (pelicano voz.rs) |
| Oferecer modo Reflow. | ✅ feito | o mesmo de "Visualização adaptada para leitura": Leitura ▸ Texto corrido |
| Exportar texto acessível. | ❌ falta | não há no código |
| Verificar conformidade PDF/UA. | ❌ falta | não há no código |
| Verificar requisitos de acessibilidade relacionados ao WCAG. | ❌ falta | não há no código |
| Corrigir problemas de estrutura lógica. | ❌ falta | não há no código |


## 17. Impressão

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Imprimir PDF. | ✅ feito | imprimir.rs (CUPS) e imprimir_windows.rs |
| Imprimir página atual. | ✅ feito | Paginas::Atual |
| Imprimir páginas selecionadas. | ✅ feito | Paginas::Intervalo |
| Imprimir intervalos. | ✅ feito | Paginas::Intervalo |
| Imprimir páginas pares. | ✅ feito | Paginas::Pares |
| Imprimir páginas ímpares. | ✅ feito | Paginas::Impares |
| Imprimir em ordem inversa. | ✅ feito | Imprimir ▸ Ordem inversa (imprimir.rs) |
| Configurar orientação. | ✅ feito | Orientacao (automática, retrato, paisagem) |
| Configurar tamanho de papel. | ✅ feito | Imprimir ▸ Papel: o da impressora, A4, Carta, Ofício/Legal, A3 ou A5 (10/11; CUPS media=, Windows dmPaperSize) |
| Configurar tamanhos personalizados. | ❌ falta | não há no código |
| Ajustar impressão à página. | ✅ feito | Imprimir ▸ Tamanho ▸ Ajustar à folha (imprimir.rs) |
| Imprimir no tamanho real. | ✅ feito | Imprimir ▸ Tamanho ▸ Tamanho real (imprimir.rs) |
| Configurar escala personalizada. | ❌ falta | não há no código |
| Imprimir em preto e branco. | ✅ feito | opção preto e branco do imprimir.rs |
| Imprimir em tons de cinza. | ✅ feito | Imprimir ▸ Cor ▸ Preto e branco (print-color-mode=monochrome) |
| Imprimir em cores. | ✅ feito | Imprimir ▸ Cor ▸ Colorido (imprimir.rs) |
| Imprimir em frente e verso. | ✅ feito | Lados (borda longa/curta) |
| Imprimir múltiplas páginas por folha. | ✅ feito | Imprimir ▸ Páginas por folha (2, 4, 6, 9) (imprimir.rs) |
| Imprimir livretos. | 🟡 parcial | Páginas ▸ Ordem de livreto: completa com brancas até múltiplo de 4 e põe na ordem de livreto; imprimir 2 por folha, frente e verso pela borda curta (core ordem_de_livreto); sem imposição pronta numa folha só |
| Imprimir pôsteres divididos em folhas. | ❌ falta | não há no código |
| Imprimir regiões selecionadas. | ❌ falta | não há no código |
| Imprimir comentários. | ✅ feito | Imprimir ▸ Comentários: Imprimir ou Só o documento (10/11; core sanitizar.rs comentarios_na_impressao); a prévia ainda mostra como na tela |
| Imprimir resumo de comentários. | 🟡 parcial | painel Comentários ▸ PDF do resumo, que se abre e imprime; sem opção direta na janela de impressão |
| Imprimir camadas conforme suas propriedades. | ❌ falta | não há no código |
| Criar configurações predefinidas de impressão. | ❌ falta | não há no código |


## 18. Produção gráfica profissional

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Visualizar separações de cores. | ❌ falta | não há no código |
| Visualizar CMYK. | ❌ falta | não há no código |
| Visualizar cores especiais. | ❌ falta | não há no código |
| Gerenciar perfis ICC. | ❌ falta | não há no código |
| Converter espaços de cores. | ❌ falta | não há no código |
| Converter RGB para CMYK. | ❌ falta | não há no código |
| Visualizar sobreimpressão (*overprint*). | ❌ falta | não há no código |
| Simular saída de impressão. | ❌ falta | não há no código |
| Identificar problemas de cores. | ✅ feito | Preflight: CMYK, RGB e cores especiais (core preflight.rs) |
| Gerenciar tintas. | ❌ falta | não há no código |
| Configurar tratamento de tintas especiais. | ❌ falta | não há no código |
| Executar verificações Preflight. | ✅ feito | Converter ▸ Preflight (preflight.rs) |
| Utilizar perfis de verificação. | ✅ feito | Preflight por destino: gráfica, escritório ou tela (core preflight.rs Destino) |
| Criar perfis personalizados. | ❌ falta | não há no código |
| Identificar erros de impressão. | ✅ feito | Preflight aponta o que impede imprimir (core preflight.rs) |
| Corrigir problemas detectados. | 🟡 parcial | Preflight ▸ Leitor de tela corrige no painel (tags, idioma, título, descrições); os de gráfica ficam em PDF/A, Comprimir e Achatar |
| Verificar fontes incorporadas. | ✅ feito | core preflight.rs |
| Verificar resolução de imagens. | ✅ feito | core preflight.rs |
| Verificar espaços de cor. | ✅ feito | core preflight.rs |
| Identificar linhas excessivamente finas. | ❌ falta | não há no código |
| Corrigir linhas finas. | ❌ falta | não há no código |
| Achatar transparências. | ❌ falta | não há no código |
| Visualizar resultado do achatamento. | ❌ falta | não há no código |
| Adicionar marcas de corte. | ❌ falta | não há no código |
| Adicionar marcas de registro. | ❌ falta | não há no código |
| Configurar caixas da página. | ✅ feito | core caixas.rs (Bleed, Trim, Art) |
| Configurar sangria (*bleed*). | ✅ feito | Caixas da página ▸ Sangria (BleedBox) (core caixas.rs) |
| Configurar área de corte (*trim*). | ✅ feito | Caixas da página ▸ Refile (TrimBox) (core caixas.rs) |
| Configurar área de mídia (*media box*). | ✅ feito | Páginas ▸ Caixas da página ▸ Folha (MediaBox): positivo corta, negativo acrescenta papel (core caixas.rs) |
| Configurar área de arte (*art box*). | ✅ feito | Caixas da página ▸ Arte (ArtBox) (core caixas.rs) |
| Configurar trapping. | ❌ falta | não há no código |
| Criar configurações de trapping. | ❌ falta | não há no código |
| Converter documentos para PDF/A. | 🟡 parcial | Converter ▸ PDF/A-2b ou PDF/A-3b (anexos com /AFRelationship e /AF); sem PDF/A-1 nem a/u (core pdfa.rs) |
| Validar PDF/A. | 🟡 parcial | verificação própria, não substitui veraPDF |
| Converter documentos para PDF/X. | ❌ falta | não há no código |
| Validar PDF/X. | ❌ falta | não há no código |
| Converter documentos para PDF/E. | ❌ falta | não há no código |
| Validar PDF/E. | ❌ falta | não há no código |
| Verificar conformidade PDF/VT. | ❌ falta | não há no código |
| Verificar conformidade PDF/UA. | ❌ falta | não há no código |
| Gerenciar perfis de conformidade. | ❌ falta | não há no código |


## 19. Comparação e análise de documentos

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Comparar duas versões de um PDF. | ✅ feito | Comentar ▸ Comparar (comparar.rs, core comparar.rs) |
| Identificar textos adicionados. | ✅ feito | Comparar ▸ Texto: “Entrou” (core comparar.rs) |
| Identificar textos removidos. | ✅ feito | Comparar ▸ Texto: “Saiu” (core comparar.rs) |
| Identificar textos modificados. | ✅ feito | Comparar ▸ Texto: trecho trocado vira um cartão “Trocado” com o antes e o depois; o resto, Saiu ou Entrou |
| Identificar alterações de formatação. | ❌ falta | não há no código |
| Identificar alterações em imagens. | 🟡 parcial | Sobrepor mostra em cor o que mudou no desenho da página |
| Identificar diferenças no layout. | 🟡 parcial | Sobrepor: vermelho só na antiga, azul só na nova |
| Visualizar documentos lado a lado. | ❌ falta | não há no código |
| Destacar diferenças. | ✅ feito | Sobrepor em vermelho e azul; lista Saiu/Entrou (comparar.rs) |
| Navegar entre diferenças. | ✅ feito | clique na página da diferença leva até ela (comparar.rs) |
| Gerar relatório de comparação. | ✅ feito | Comparar ▸ Texto ▸ Relatório PDF…: cada mudança (saiu, entrou, trocado com antes e depois) com a página (pelicano comparar.rs relatorio) |
| Visualizar resumo das alterações. | ✅ feito | Comparar ▸ Texto lista o que saiu e o que entrou, com a página |
| Comparar documentos grandes. | ❌ falta | não há no código |
| Analisar alterações em documentos assinados. | ✅ feito | Versões ▸ Comparar mostra o que mudou depois de cada assinatura (texto que saiu e entrou, Sobrepor no desenho) |


## 20. Automação, processamento em lote e JavaScript

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Criar ações automatizadas. | ✅ feito | Converter ▸ Fluxos em lote (fluxos.rs) |
| Executar ações predefinidas. | ✅ feito | Fluxos em lote ▸ Modelos prontos (fluxos.rs) |
| Executar ações personalizadas. | ✅ feito | Fluxos em lote: arrastar os blocos na ordem desejada |
| Processar múltiplos arquivos. | ✅ feito | Fluxos em lote: pasta, PDFs ou imagens na entrada |
| Automatizar conversões. | ✅ feito | Fluxos em lote: saída Word, planilha, PNG ou PDF/A |
| Automatizar otimizações. | ✅ feito | Fluxos em lote: Comprimir, Embutir fontes, Linearizar |
| Automatizar aplicação de marcas d'água. | ✅ feito | Fluxos em lote, bloco Marca d'água |
| Automatizar alterações de segurança. | ✅ feito | Fluxos em lote: senha, assinatura, tarjar padrões, apagar metadados |
| Automatizar verificações. | ❌ falta | não há no código |
| Importar configurações de ações. | ❌ falta | não há no código |
| Exportar configurações de ações. | ❌ falta | não há no código |
| Executar JavaScript compatível com a API do Acrobat. | 🟡 parcial | Converter ▸ Script roda JavaScript com API própria (pdf.*), não a do Acrobat |
| Criar scripts associados ao documento. | ❌ falta | não há no código |
| Executar scripts em eventos. | ❌ falta | não há no código |
| Adicionar scripts aos campos de formulário. | ❌ falta | não há no código |
| Criar validações personalizadas. | ❌ falta | não há no código |
| Criar cálculos personalizados. | 🟡 parcial | Regras e Tab ▸ Fórmula (Qtd * [Valor] - Desconto), sem JavaScript livre |
| Controlar ações de botões. | ❌ falta | não há no código |
| Manipular propriedades do documento por script. | ❌ falta | não há no código |
| Manipular campos de formulário. | ✅ feito | Script: pdf.fields() e pdf.setField() (scripts.rs) |
| Configurar ações na abertura do documento. | ❌ falta | não há no código |
| Abrir editor JavaScript. | ✅ feito | Converter ▸ Script abre o editor ao lado da página (scripts.rs) |
| Depurar scripts. | ❌ falta | não há no código |
| Adicionar pontos de interrupção. | ❌ falta | não há no código |
| Inspecionar variáveis. | ❌ falta | não há no código |
| Gerenciar scripts existentes. | ❌ falta | não há no código |
| Converter PostScript em PDF. | ❌ falta | não há no código |
| Aplicar configurações de conversão PostScript. | ❌ falta | não há no código |
| Configurar incorporação de fontes. | ❌ falta | não há no código |
| Utilizar perfis de geração PDF. | ❌ falta | não há no código |
| Monitorar pastas para conversão automática (*watched folders*). | ❌ falta | não há no código |
| Compartilhar configurações de geração. | ❌ falta | não há no código |


## 21. Pesquisa avançada

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Pesquisar texto no documento. | ✅ feito | Ctrl+F, busca por linha de texto (busca.rs) |
| Pesquisar palavras inteiras. | ✅ feito | Ctrl+F ▸ Palavra inteira; Trocar respeita (10/11; core objetos.rs achar) |
| Diferenciar maiúsculas de minúsculas. | ✅ feito | Ctrl+F ▸ Maiúsculas/minúsculas; Trocar respeita (10/11) |
| Pesquisar expressões. | ❌ falta | não há no código |
| Pesquisar em comentários. | ✅ feito | filtro do painel Comentários (revisao.rs) |
| Pesquisar em marcadores. | ✅ feito | painel Marcadores ▸ Procurar nos marcadores (10/11) |
| Pesquisar em campos de formulário. | ✅ feito | Ctrl+F lista os campos com o termo no nome ou no valor e leva à página (10/11) |
| Pesquisar em anexos. | ✅ feito | Ctrl+F procura no nome e no texto dos anexos de texto (até 4 MB cada) (10/11) |
| Pesquisar em camadas. | ❌ falta | não há no código |
| Pesquisar em vários documentos. | ✅ feito | Ctrl+F ▸ Procurar numa pasta…: PDFs da pasta e subpastas, lista arquivo, página e trecho; clicar abre na página (busca.rs, 30/11) |
| Utilizar operadores booleanos. | ❌ falta | não há no código |
| Pesquisar palavras próximas. | ❌ falta | não há no código |
| Pesquisar variações de palavras. | ✅ feito | Ctrl+F ▸ Variações: plural, gênero e conjugação comuns (contrato acha contratos, contratada, contratou); acentos e maiúsculas ignorados por padrão, contam com Acentos/Maiúsculas ligados (core objetos.rs raiz) |
| Criar índices de pesquisa. | ❌ falta | não há no código |
| Pesquisar índices existentes. | ❌ falta | não há no código |
| Salvar resultados de pesquisa. | ✅ feito | barra de busca (Ctrl+F) ▸ ícone de exportar: os achados em CSV, com página e linha (pelicano busca.rs Exportar) |
| Exportar resultados para PDF. | ✅ feito | Ctrl+F ▸ ícone PDF: o termo, o total e cada linha com a página num PDF novo (pelicano busca.rs `achados_pdf`); também em CSV |
| Exportar resultados para CSV. | ✅ feito | Ctrl+F ▸ botão de salvar: página, posição e linha (10/11) |


## 22. Recursos de engenharia, medições e PDF 3D

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Medir distâncias. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Medir perímetros. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Medir áreas. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Configurar escala. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Configurar unidades. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Adicionar marcações de medição. | ✅ feito | distância, perímetro, área, escala, unidades e medidas gravadas (core medida.rs, medir.rs) |
| Ajustar medições por pontos de referência. | ✅ feito | Escala… calibra por uma linha de tamanho conhecido (medir.rs) |
| Utilizar encaixe em pontos e linhas. | ✅ feito | Ímã gruda nos cantos e pontas das linhas (medir.rs) |
| Visualizar modelos 3D incorporados. | ❌ falta | não há no código |
| Adicionar modelos 3D compatíveis. | ❌ falta | não há no código |
| Rotacionar modelos. | ❌ falta | não há no código |
| Aplicar zoom em modelos. | ❌ falta | não há no código |
| Alterar visualizações. | ❌ falta | não há no código |
| Medir distâncias entre pontos 3D. | ❌ falta | não há no código |
| Medir ângulos. | 🟡 parcial | Medir ▸ Ângulo na página (core medida.rs), sem modelo 3D |
| Medir raios. | ❌ falta | não há no código |
| Medir distâncias perpendiculares. | ❌ falta | não há no código |
| Utilizar pontos de encaixe. | ❌ falta | não há no código |
| Configurar unidades dos modelos. | ❌ falta | não há no código |
| Criar visualizações predefinidas. | ❌ falta | não há no código |
| Visualizar PDFs com informações geográficas. | ❌ falta | não há no código |
| Identificar coordenadas. | ❌ falta | não há no código |
| Navegar por localizações. | ❌ falta | não há no código |
| Medir distâncias geográficas. | ❌ falta | não há no código |
| Medir áreas geográficas. | ❌ falta | não há no código |
| Configurar unidades geográficas. | ❌ falta | não há no código |
| Importar dados geográficos compatíveis. | ❌ falta | não há no código |
| Exportar marcações geográficas. | ❌ falta | não há no código |


## 23. Multimídia e documentos interativos

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Adicionar vídeos ao PDF. | ❌ falta | não há no código |
| Adicionar arquivos de áudio. | ❌ falta | não há no código |
| Vincular conteúdo multimídia externo. | ❌ falta | não há no código |
| Reproduzir multimídia compatível. | ❌ falta | não há no código |
| Controlar propriedades da reprodução. | ❌ falta | não há no código |
| Adicionar objetos interativos. | ❌ falta | não há no código |
| Configurar ações associadas a elementos. | ❌ falta | não há no código |
| Configurar ações de abertura de página. | ❌ falta | não há no código |
| Configurar ações de clique. | ❌ falta | não há no código |
| Configurar transições de página compatíveis. | ❌ falta | não há no código |
| Criar botões interativos. | ❌ falta | não há no código |
| Associar botões a arquivos e links. | ❌ falta | não há no código |
| Abrir anexos incorporados. | ✅ feito | painel Anexos ▸ Abrir: anexo PDF abre numa aba nova; outros tipos só Salvar… (de propósito: podem ser programas) |
| Criar PDF Portfolios. | ❌ falta | não há no código |
| Adicionar documentos a Portfolios. | ❌ falta | não há no código |
| Criar pastas em Portfolios. | ❌ falta | não há no código |
| Extrair arquivos de Portfolios. | 🟡 parcial | painel Anexos salva cada arquivo, sem a estrutura de Portfolio |
| Organizar componentes de Portfolios. | ❌ falta | não há no código |


## 24. Preferências e personalização

| Item | Estado | Evidência / o que falta |
|---|---|---|
| Definir aplicativo padrão para PDF. | ✅ feito | Configurações ▸ Leitor de PDF padrão ▸ Tornar padrão (leitor_padrao.rs) |
| Configurar idioma. | ✅ feito | Configurações ▸ Idioma: português, inglês ou espanhol, com a ajuda e as mensagens (pelicano idioma.rs, dados/*.json) |
| Configurar aparência da interface. | ✅ feito | tema claro e escuro (Configurações > Aparência) |
| Personalizar barra de ferramentas. | ❌ falta | não há no código |
| Personalizar painéis. | 🟡 parcial | liga e desliga o painel Ferramentas e a faixa (Configurações), sem escolher o conteúdo |
| Personalizar ações rápidas. | ❌ falta | não há no código |
| Configurar atalhos de teclado disponíveis. | 🟡 parcial | atalhos fixos, listados na Ajuda (F1), não configuráveis |
| Configurar comportamento de abertura. | ❌ falta | não há no código |
| Configurar visualização inicial. | ✅ feito | Configurações ▸ Zoom ao abrir: Largura, Inteira ou Manter |
| Configurar preferências de zoom. | ✅ feito | Configurações ▸ Zoom ao abrir (configuracoes.rs) |
| Configurar renderização de fontes. | ❌ falta | não há no código |
| Configurar acessibilidade. | ❌ falta | não há no código |
| Configurar mecanismos de segurança. | ❌ falta | não há no código |
| Configurar preferências de JavaScript. | ❌ falta | não há no código |
| Configurar certificados. | ❌ falta | não há no código |

