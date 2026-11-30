# Metadados: passo a passo

Há dois tipos: os do **PDF** (título, autor… gravados dentro do arquivo) e os do **pacote Snap**
(site, contato, descrição que aparecem na Snap Store).

## 1. Metadados do PDF

### Ver e editar

1. Abra o PDF no FeatherPDF.
2. Aperte **Ctrl+D** (ou **☰ Menu ▸ Propriedades do documento…**).
3. Edite **Título**, **Autor**, **Assunto** e **Palavras-chave**. O resto (aplicativo, gerador do PDF,
   datas, versão, páginas, tamanho, arquivo) é só leitura.
4. Clique em **Gravar** na janela. A mudança vai para o documento aberto (Ctrl+Z desfaz).
5. Salve o arquivo (**Ctrl+S**) para gravar no disco.

### Apagar todos os metadados

- **Limpar e sanitizar** (painel Ferramentas): tira metadados do documento, das páginas e das imagens,
  inclusive o EXIF das fotos (câmera, GPS), junto com JavaScript, anexos e links externos.
- **Tarjar** com **“Também tirar metadados e anexos”** marcado: faz o mesmo ao aplicar a tarja.
- **Fluxos**: o bloco **apagar metadados** faz isso em vários arquivos de uma vez.

## 2. Metadados do pacote Snap

Ficam em [`snap/snapcraft.yaml`](../snap/snapcraft.yaml):

| Campo | Para que serve |
|---|---|
| `summary` / `description` | Texto da página na Snap Store |
| `website` | Site do projeto |
| `contact` | Contato (`mailto:` ou link) |
| `issues` / `source-code` | Onde relatar problemas / código-fonte |
| `license` | Licença (SPDX) |
| `icon` | Ícone da loja |

Para publicar a mudança:

1. Edite os campos em `snap/snapcraft.yaml`.
2. Gere o pacote na raiz do repositório: `snapcraft pack`.
3. Envie: `snapcraft upload --release=stable featherpdf_<versão>_amd64.snap`.
4. Confira em <https://snapcraft.io/featherpdf/listing>. Se a loja ainda mostrar o valor antigo
   (um campo editado antes à mão no painel da loja vence o do arquivo), corrija ali em **Listing**.
