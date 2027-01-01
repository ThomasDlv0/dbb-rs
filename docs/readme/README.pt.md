<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logotipo do DBB: uma barra de busca e o painel dela">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Seus comandos, suas soluções e suas notas de aula, a um atalho de teclado.</strong><br>
  Um aplicativo de desktop em dez idiomas, para macOS, Windows e Linux.
</p>

<p align="center">
  <a href="README.de.md"><img src="../../site/images/flag-de.svg" width="20" align="absmiddle" alt=""> Deutsch</a>
  &nbsp;·&nbsp;
  <a href="../../README.md"><img src="../../site/images/flag-en.svg" width="20" align="absmiddle" alt=""> English</a>
  &nbsp;·&nbsp;
  <a href="README.es.md"><img src="../../site/images/flag-es.svg" width="20" align="absmiddle" alt=""> Español</a>
  &nbsp;·&nbsp;
  <a href="../../README.fr.md"><img src="../../site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> Français</a>
  &nbsp;·&nbsp;
  <a href="README.it.md"><img src="../../site/images/flag-it.svg" width="20" align="absmiddle" alt=""> Italiano</a>
  &nbsp;·&nbsp;
  <a href="README.nl.md"><img src="../../site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> Nederlands</a>
  &nbsp;·&nbsp;
  <a href="README.pl.md"><img src="../../site/images/flag-pl.svg" width="20" align="absmiddle" alt=""> Polski</a>
  &nbsp;·&nbsp;
  <img src="../../site/images/flag-pt.svg" width="20" align="absmiddle" alt=""> <strong>Português</strong>
  &nbsp;·&nbsp;
  <a href="README.ru.md"><img src="../../site/images/flag-ru.svg" width="20" align="absmiddle" alt=""> Русский</a>
  &nbsp;·&nbsp;
  <a href="README.uk.md"><img src="../../site/images/flag-uk.svg" width="20" align="absmiddle" alt=""> Українська</a>
</p>

<p align="center">
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Baixar</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/pt/">Site</a> ·
  <a href="#o-dbb-em-imagens">Demos</a> ·
  <a href="#o-que-o-dbb-sabe-fazer">Funções</a> ·
  <a href="#atalhos-de-teclado">Atalhos</a> ·
  <a href="#seus-dados">Seus dados</a> ·
  <a href="#para-desenvolvedores">Desenvolver</a>
</p>

O DBB guarda o que você sempre acaba procurando de novo: um comando, um problema e a solução dele, uma nota de aula. Cada um deles é uma **nota**.

Pressione <kbd>⌥ Espaço</kbd> (<kbd>Alt+Espaço</kbd> no Windows e no Linux): uma barra de busca abre por cima do aplicativo em que você está. Digite algumas letras, a nota aparece, e <kbd>Enter</kbd> copia o comando.

- **Suas notas ficam com você.** Elas estão no seu computador, e o DBB funciona sem internet e sem conta.
- **Uma IA pode escrevê-las com você**, online ou direto no seu computador. Você pode escrever para ela, ou falar. É opcional.
- **Claude, ChatGPT e outras IAs podem buscar nelas**, se você permitir.
- **Seus computadores podem ter as mesmas notas**, com um servidor só seu. Também é opcional.

## O DBB em imagens

### Encontrar um comando com algumas letras

![A barra de busca do DBB: ao digitar “cert”, aparece a nota “Renew a Let's Encrypt certificate” com a prévia, depois Enter copia o comando](../demos/en/search.gif)

“cert” encontra “certificate” e “certbot”. A prévia mostra a nota, e <kbd>Enter</kbd> copia o primeiro bloco de código dela, pronto para colar no terminal.

### Escrever uma nota

![O editor do DBB: uma nova nota do tipo Comando, com o título, um bloco de código, a prévia em Markdown e o salvamento](../demos/en/editor.gif)

<kbd>⌘ N</kbd> abre uma nova nota. Escolha o tipo, e um modelo de texto é preenchido. Você escreve em Markdown, <kbd>⌘ P</kbd> mostra a prévia e <kbd>⌘ S</kbd> salva.

### Deixar a IA completar uma nota

![O assistente de IA do DBB: ele recebe a causa de um erro de SSH e acrescenta uma seção à nota; os acréscimos ficam destacados e depois são mantidos](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> abre a conversa com a IA. Dê a ela um erro, anotações soltas ou uma instrução: ela altera a nota, e o que escreveu fica destacado até você manter ou desfazer.

### Falar em vez de digitar

![O ditado do DBB: um clique no microfone, a frase se escreve enquanto você fala e depois vai para a IA, que acrescenta uma verificação à nota](../demos/en/dictation.gif)

Clique no microfone, fale, envie. O texto é escrito no seu computador, e sua voz não sai dele.

### Ajustar o DBB do seu jeito

![As configurações do DBB: o tipo “Course note” vira “Study sheet”, e a busca mostra o novo nome](../demos/en/settings.gif)

Renomeie os tipos de nota: aqui, “Course note” vira “Study sheet”, e a busca acompanha. No macOS 26 ou mais novo, também dá para ajustar o vidro das janelas, fosco ou transparente.

<sub>As demos usam a interface real do aplicativo, em inglês e com notas de exemplo. A digitação está acelerada, e as respostas da IA são exemplos. O ditado está na velocidade real, com uma voz sintética.</sub>

## Instalar o DBB

Baixe o arquivo para o seu sistema na [versão mais recente](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| Sistema | Arquivo |
| --- | --- |
| **Mac**, com chip Apple ou Intel (macOS 11 ou mais novo) | `DBB_…_universal.dmg`: abra e arraste o DBB para Aplicativos |
| **Windows** | `DBB_…_x64-setup.exe`: execute |
| **Linux** | `DBB_…_amd64.AppImage`: torne executável e inicie |

Para Debian e Ubuntu, também há um `.deb`. O AppImage é a melhor escolha: com ele, as atualizações automáticas são mais simples.

### A primeira vez que você abre

Seu sistema vai desconfiar, porque o DBB não é assinado por um editor reconhecido: isso exige uma conta paga da Apple e um certificado para Windows. Você só faz isto uma vez:

- **Mac**: feche a mensagem, abra Ajustes do Sistema → Privacidade e Segurança e clique em “Abrir Mesmo Assim”, bem embaixo. Ou, no Terminal: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: clique em “Mais informações” e depois em “Executar assim mesmo”.

[O guia de instalação](https://thomasdlv0.github.io/dbb-rs/pt/install.html) explica cada etapa, sistema por sistema.

### Atualizações

O DBB procura uma nova versão ao iniciar e depois a cada 6 horas. Quando há uma, um **ponto laranja** aparece no ícone dele, na barra de menus no Mac e na área de notificação nos outros sistemas. Clique no ícone e depois em “Instalar a atualização…”: o DBB baixa, instala e reinicia.

Cada versão é assinada: o aplicativo recusa um arquivo que não tenha sido publicado pelo projeto.

## Seus primeiros passos

1. Abra a barra de busca com <kbd>⌥ Espaço</kbd> ou <kbd>Alt+Espaço</kbd>.
2. Digite o que você quer anotar, por exemplo “limpar o cache DNS”. Ainda não há nada parecido, então <kbd>Enter</kbd> cria uma nota com esse título.
3. Escolha o tipo “Comando” e escreva o seu no bloco de código que já está lá.
4. Salve com <kbd>⌘ S</kbd> ou <kbd>Ctrl+S</kbd>. A barra de busca volta.
5. Da próxima vez, digite “dns” e <kbd>Enter</kbd>: seu comando está copiado.

## O que o DBB sabe fazer

### Encontrar

- **Busca instantânea** nos títulos, nos conteúdos e nas tags, sem ligar para acentos e maiúsculas. `#docker` mostra só as notas que têm essa tag.
- **Uma busca que perdoa.** Basta um erro de digitação, uma pergunta inteira ou meia palavra: “ngnix” encontra Nginx, e “como limpar o dns” encontra “Limpar o cache DNS”. Tudo acontece no seu computador, sem IA e de graça.
- **Suas últimas notas primeiro.** Antes de você digitar qualquer coisa, a barra sugere as que você viu por último.
- **Uma barra que abre do jeito que você deixou**: a mesma busca, a mesma nota selecionada.
- **Favoritos.** A estrela de uma nota a coloca nos seus favoritos, e a estrela da barra mostra só os seus favoritos.
- **Vários comandos em uma nota.** <kbd>Enter</kbd> copia o primeiro, <kbd>⌘ 2</kbd> ou <kbd>Ctrl+2</kbd> o segundo, e assim por diante até 9.
- **Um botão “Terminal”** em cada comando. Ele digita o comando no seu terminal sem executá-lo: você relê e pressiona <kbd>Enter</kbd>. No Mac, é o Terminal, ou o iTerm se estiver aberto; no Windows, o PowerShell; no Linux, o terminal abre e o comando está pronto para colar.
- **Cores úteis**: o comando, suas opções e seus caminhos se distinguem, e os erros de uma mensagem chamam a atenção.

### Escrever

- **Três tipos de nota**, cada um com seu modelo de texto: problema → solução, nota de aula e comando. Em Configurações → Notas, você muda o nome, a cor e o modelo de texto deles, e os arrasta para mudar a ordem. Uma nova nota começa com o primeiro.
- **Markdown com prévia**: títulos, listas, negrito, blocos de código.
- **Arquivos anexados**, que o DBB chama de fontes: PDF, imagens, Word, PowerPoint ou qualquer outra coisa. Solte-os sobre a nota, cole uma captura de tela ou clique em “Anexar”. Um clique mostra a prévia: imagens, PDFs, arquivos de texto, documentos do Word e do PowerPoint. Um programa nunca é executado, só mostrado na pasta dele.
- **Um rascunho automático.** Se o computador desligar enquanto você escreve, sua nota volta como você a deixou.
- **Uma lixeira.** Uma nota excluída fica lá por 30 dias, com seus arquivos anexados, em Configurações → Notas.
- **Exportação e importação**, em Configurações → Notas. A exportação reúne todas as suas notas em um arquivo ZIP, com um arquivo Markdown por nota e os arquivos anexados. A importação o lê de volta, neste computador ou em outro, sem criar duplicatas.

### Ter a ajuda de uma IA

No editor, <kbd>⌘ J</kbd> ou <kbd>Ctrl+J</kbd> abre uma conversa ao lado da sua nota. Você pode:

- colar anotações soltas, uma mensagem de erro ou a saída de um comando, e deixar a IA transformar isso em nota;
- pedir uma alteração, como “adicione a causa” ou “mais curta”;
- fazer uma pergunta, sem mexer na nota;
- anexar imagens, PDFs ou arquivos de texto, conforme o que o modelo consegue ler.

O que a IA escreve fica destacado: você mantém ou desfaz com um clique. E se você pedir uma nota que já tem, ela avisa e oferece abri-la.

Escolha sua IA em Configurações → Assistente de IA:

| IA | Do que você precisa |
| --- | --- |
| Claude | uma [chave de API da Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | uma [chave de API da OpenAI](https://platform.openai.com/api-keys) |
| Gemini | uma [chave de API do Google](https://aistudio.google.com/api-keys) |
| Mistral | uma [chave de API da Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | uma [chave de API da DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | uma [chave de API da Kimi](https://platform.kimi.ai/console/api-keys) |
| **Um modelo no seu computador** | [Ollama](https://ollama.com) e um modelo, por exemplo com `ollama pull gemma4`. É grátis, e nada passa pela internet |

Uma chave de API é cobrada conforme o uso, separada das assinaturas do Claude ou do ChatGPT. O DBB mostra o preço estimado de uma mensagem e depois o preço real embaixo de cada resposta.

### Ditar suas mensagens

Na conversa com a IA, um microfone escreve o que você diz enquanto você fala. Tudo acontece no seu computador: sua voz não sai dele, e é grátis.

Ative em Configurações → Assistente de IA → Ditado. O DBB baixa um modelo de 485 MB, uma única vez. Você escolhe o idioma que fala, entre os dez, e nada sai até você enviar a mensagem.

Se o seu computador não acompanhar, o texto inteiro chega quando você para de falar. É preciso um Mac com chip Apple, ou um processador Intel ou AMD com AVX2, presente na maioria desde 2013. O modelo é o [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b), da NVIDIA, e o motor é o [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Abrir suas notas para outras IAs

Claude, ChatGPT e outros apps de IA podem buscar, ler e escrever suas notas. Você pede “o que eu tinha anotado sobre o certificado do servidor?” ou “faça uma nota do que acabamos de resolver”, com a sua assinatura de sempre e sem chave de API.

Em Configurações → Assistente de IA, em “Suas notas em outras IAs”, clique no seu app:

| App | O que falta fazer |
| --- | --- |
| Claude, o app para computador | confirmar a instalação no Claude |
| ChatGPT, o app para computador | fechar e abrir de novo. Também é adicionado ao Codex |
| LM Studio e VS Code | confirmar no app |
| Outro, como Cursor ou Jan | colar nas configurações de MCP dele o que o DBB acabou de copiar |

Com o Claude Code, no Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

O app fala diretamente com o DBB no seu computador, mesmo que o DBB não esteja aberto. Depois, uma IA online envia ao provedor dela as notas que leu, como o resto da conversa. Um modelo do LM Studio não envia nada. Nenhuma delas pode excluir uma nota, e quando uma delas altera uma nota, a versão anterior fica 30 dias na lixeira.

As versões web e móveis dessas IAs não veem suas notas: elas não têm acesso ao seu computador.

### Deixar do seu gosto

- **O atalho** pode ser mudado em Configurações → Geral, ou pelo ícone do DBB. Você pode gravar a combinação que quiser.
- **A aparência** é ajustada em Configurações → Aparência:

  | Sistema | O que dá para ajustar |
  | --- | --- |
  | macOS 26 ou mais novo | o verdadeiro Liquid Glass, fosco ou transparente, e a tonalidade dele |
  | macOS mais antigos | um vidro fosco, ativado ou não |
  | Windows | a transparência das janelas, de 0 a 100%, e o desfoque |
  | Linux | a transparência das janelas, de 0 a 100% |

- **O tema**, claro ou escuro, acompanha o seu sistema.
- **O idioma** também, e são dez: alemão, espanhol, francês, holandês, inglês, italiano, polonês, português, russo e ucraniano. Você pode escolher outro em Configurações → Geral. Suas notas nunca são traduzidas, e a IA responde no idioma em que você escreve para ela. As traduções foram escritas com uma IA: se uma frase soar errada, [avise](https://github.com/ThomasDlv0/dbb-rs/issues).
- **O ícone do DBB**, na barra de menus ou na área de notificação, abre a busca, uma nova nota ou as configurações, e permite abrir o DBB ao iniciar a sessão.

## Atalhos de teclado

<kbd>⌘</kbd> no Mac, <kbd>Ctrl</kbd> no Windows e no Linux. O aplicativo inteiro funciona pelo teclado.

**Na barra de busca**

| Teclas | Ação |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | escolher uma nota |
| <kbd>Enter</kbd> | copiar o comando, ou abrir a nota se ela não tiver nenhum |
| <kbd>⌘/Ctrl</kbd> + <kbd>2</kbd> a <kbd>9</kbd> | copiar outro comando da nota: o segundo, o terceiro… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | editar a nota |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nova nota, com o que você digitou como título se nada corresponder |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | adicionar a nota aos favoritos, ou removê-la |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | mostrar os favoritos, ou todas as notas |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | abrir as configurações |
| <kbd>Esc</kbd> | limpar a busca, depois sair dos favoritos, depois fechar |

**No editor**

| Teclas | Ação |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | salvar |
| <kbd>⌘/Ctrl</kbd> + <kbd>Enter</kbd> | salvar e fechar |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | alternar entre a escrita e a prévia |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | abrir ou fechar a conversa com a IA |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | ditar uma mensagem para a IA, ou parar o ditado |
| <kbd>Enter</kbd>, na conversa | enviar a mensagem (<kbd>Shift</kbd> + <kbd>Enter</kbd> para uma nova linha) |
| <kbd>Esc</kbd> | parar o ditado ou a IA, depois fechar a conversa, depois a nota |

## Sincronizar seus computadores

Se você tem vários computadores, um pequeno servidor só seu pode dar a todos as mesmas notas.

1. **Instale o servidor** seguindo [o guia dele](https://thomasdlv0.github.io/dbb-rs/server.html) (em inglês): Docker, PostgreSQL, HTTPS e backups. Ninguém pode se cadastrar sozinho: é você quem cria as contas.
2. **Conecte cada computador** em Configurações → Sincronização, com o endereço do servidor, seu usuário e sua senha.

O resto é automático:

- O que você altera é enviado em segundos. O que vem dos seus outros computadores chega ao iniciar, ao abrir a barra de busca e a cada 5 minutos.
- Notas, favoritos e arquivos anexados acompanham, até 30 MB por arquivo. Suas configurações e as últimas notas vistas ficam em cada computador.
- Se uma nota mudar em dois computadores ao mesmo tempo, as duas alterações são combinadas. Quando afetam as mesmas linhas, fica a mais recente, e a outra é guardada em uma nota separada, “(outra versão)”.
- Sem conexão, o DBB funciona como sempre e se atualiza depois.

Lembre-se de manter seu servidor atualizado: os arquivos anexados precisam da versão 0.4.8, e os favoritos, da 0.5.2.

## Seus dados

Suas notas estão em um único arquivo, `dbb.sqlite3` (um banco de dados SQLite). Os arquivos anexados ficam ao lado, na pasta `sources`, com seus nomes reais.

| Sistema | Pasta |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Suas chaves de API e sua conexão com o servidor ficam no chaveiro do seu sistema, nunca nesse arquivo. **Ele não é criptografado: não coloque senhas nem chaves de API nas suas notas.**

Isto é tudo o que o DBB envia pela internet:

| Quando | O quê | Para quem |
| --- | --- | --- |
| ele procura uma atualização | nada das suas notas | GitHub |
| você escreve para uma IA online | a nota aberta, seus tipos de nota, a conversa e os arquivos que você anexa. Para uma nova nota, também trechos das 5 notas mais parecidas, para ver se ela já existe | a IA que você escolheu |
| você ativa o ditado | nada das suas notas, nem da sua voz: o DBB baixa o modelo, uma única vez | Hugging Face |
| uma IA que você conectou lê suas notas | nada por parte do DBB: é o app dessa IA que envia as notas que leu | o provedor desse app |
| você entra em um servidor DBB | suas notas, seus favoritos e seus arquivos anexados | seu servidor |

O DBB não envia nenhuma estatística de uso.

## Se algo não funcionar

- **O macOS pede acesso ao chaveiro depois de uma atualização.** Escolha “Permitir Sempre”. O DBB não tem certificado da Apple, então o macOS vê cada versão como um aplicativo novo.
- **O macOS pede o microfone de novo depois de uma atualização.** É pelo mesmo motivo: permita outra vez.
- **O macOS pergunta se o DBB pode controlar o Terminal.** É para o botão “Terminal”, só na primeira vez.
- **O atalho não responde no Linux.** Com o Wayland, alguns ambientes gráficos bloqueiam os atalhos dos aplicativos. Nas configurações do seu ambiente gráfico, crie um atalho que execute `dbb`: se o aplicativo já estiver em execução, ele abre a barra de busca. `dbb --new` abre uma nova nota, e `dbb --settings`, as configurações.
- **Não há desfoque no Linux.** Ele depende do ambiente gráfico (GNOME, KDE…): um aplicativo não consegue ativá-lo sozinho.
- **O desfoque não aparece no Windows.** Confira “Efeitos de transparência” em Configurações → Personalização → Cores. O Windows também o desativa na economia de bateria e quando a janela não está em primeiro plano.
- **O Claude ou o ChatGPT não vê suas notas.** Feche o app e abra de novo. Se você moveu o DBB desde então, clique de novo no botão desse app em Configurações → Assistente de IA.
- **O Ollama não responde.** Confira se ele está em execução. Se ele roda em outro computador da sua rede, informe o endereço em Configurações → Assistente de IA.

## Para desenvolvedores

Como compilar, testar e publicar o DBB está explicado [no README em inglês](../../README.md#for-developers).

## Licença

O DBB é de código aberto, sob a [licença MIT](../../LICENSE). Você pode usar, alterar e compartilhar o código, até em um produto pago, desde que mantenha o aviso de direitos autorais e o texto da licença.

Duas coisas ficam de fora: os logotipos dos provedores de IA, que pertencem às suas marcas ([detalhes](../../apps/desktop/src/logos.rs)), e a fonte do site, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), sob a [SIL Open Font License](../../site/fonts/OFL.txt).
