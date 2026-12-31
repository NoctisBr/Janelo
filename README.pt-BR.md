<img src="ui/icone.png" width="96" alt="Ícone do Janelo">

# Janelo

**Jogos em janela, sem bordas.** O Janelo tira a borda dos jogos em janela e mantém o clique onde o mouse realmente está.

[Read in English](README.md)

https://github.com/user-attachments/assets/974b5cb9-0fc1-4fc2-b7aa-a889b97aac67

![Tela principal do Janelo](docs/screenshot-pt-BR.jpg)

## Por quê

Quando você joga em modo janela, a borda ocupa espaço na tela e distrai. O Janelo tira essa borda: sobra mais espaço para o jogo e o monitor fica mais limpo.

![O mesmo jogo com borda e sem borda](docs/before-after-pt-BR.jpg)

Já usei alternativas e achei a interface meio confusa, então quis fazer a mais simples possível. De quebra, dá para cobrir de preto tudo o que sobra em volta do jogo, perfeito para monitores OLED:

![O resto da tela ficando preto em volta do jogo](docs/dim.gif)

## O que ele faz

- Encontra só os jogos abertos e mostra tudo de forma simples
- Tira a borda da janela
- Realinha o mouse, com um modo mais forte para jogos teimosos
- Move e redimensiona o jogo com facilidade, arrastando na prévia do monitor
- Silencia o jogo quando você sai dele com Alt + Tab
- Escurece em volta: cobre de preto o resto da tela enquanto você joga
- Lembra os ajustes de cada jogo, mesmo depois de reiniciar
- Funciona com vários jogos ao mesmo tempo e em vários monitores
- Atalhos globais, todos opcionais
- Cópia das configurações, para guardar e recuperar quando precisar
- 16 idiomas

![Vários jogos organizados em um monitor](docs/multi-pt-BR.jpg)

## Instalar

1. Baixe o `Janelo.zip` na página de [Releases](https://github.com/NoctisBr/Janelo/releases/latest) e extraia.
2. Abra o `Janelo.exe`. Não precisa instalar nada.
3. Abra o jogo em **modo janela** e clique em **Tirar a borda**.

O arquivo ainda não tem assinatura, então o Windows pode avisar que o editor é desconhecido. Feito para Windows 11, 64 bits.

## Jogos online e anti-cheat

O Janelo só usa funções comuns de janela do Windows. Ele nunca lê nem altera a memória ou os arquivos do jogo. Mesmo assim, ninguém pode garantir como cada anti-cheat reage. Em jogos online, use por sua conta.

## Ajuda e ideias

Achou um problema ou tem uma sugestão? Abra uma [issue](https://github.com/NoctisBr/Janelo/issues), para a resposta ajudar outras pessoas também. Se preferir, escreva para janelo.app@gmail.com.

## Apoie

A versão do GitHub é grátis e vai continuar assim. Se o Janelo te ajudou e você quiser retribuir:

**Pix** (chave aleatória, em nome de Sérgio Marçoli Jr)

```
818e0a99-cd9a-4a4c-8845-bed2eda2da7f
```

**Cartão ou PayPal:** [ko-fi.com/sergiomarcolijr](https://ko-fi.com/sergiomarcolijr)

## Configurações

Ficam em `%APPDATA%\Janelo\config.json`. O Janelo não acessa a internet nem coleta dados.

Em **Configurações > Cópia das configurações** você escolhe uma pasta, e o Janelo salva nela um arquivo com todas as suas configurações. Dica: use a pasta de um serviço de nuvem. Depois de formatar o PC, escolha a mesma pasta e clique em **Usar a cópia**.

## Traduções

Os textos ficam em [`idiomas`](idiomas), um arquivo JSON por idioma. Correções de falantes nativos são muito bem-vindas. A compilação para se faltar uma frase em algum idioma.

## Compilar

Você precisa do Rust com o alvo `x86_64-pc-windows-gnu` e do MinGW-w64 no PATH.

```
cargo build --release --target x86_64-pc-windows-gnu
```

Os links e o e-mail da tela Sobre vêm do `projeto.json`. Um campo vazio esconde o botão.

## Licença

Copyright (c) 2026 Sérgio Marçoli Jr. O Janelo usa a [GNU GPL, versão 3](LICENSE): você pode usar, estudar, modificar e distribuir. Se distribuir uma cópia ou versão modificada, de graça ou não, ela precisa continuar sob a GPLv3 e com o código disponível. As versões 1.0.0 e 1.1.0 saíram sob a licença MIT.

A interface é feita com [Slint](https://slint.dev), usado sob a GPLv3, e a fonte é a [Figtree](https://github.com/erikdkennedy/figtree), sob a SIL Open Font License. Veja [THIRD-PARTY.txt](THIRD-PARTY.txt).

Os nomes e ícones dos jogos nas imagens pertencem aos seus donos. O Janelo não tem ligação com eles.

Feito com a ajuda do Claude.
