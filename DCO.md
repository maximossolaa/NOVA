# Developer Certificate of Origin (DCO)

**Status:** mecanismo inicial de confirmação de origem das contribuições.

A NOVA utiliza o Developer Certificate of Origin (DCO) para registrar que a pessoa que envia uma contribuição declara ter o direito de submetê-la e aceita a licença aplicável. O DCO não transfere a titularidade dos direitos autorais ao fundador ou ao projeto.

O texto oficial e sua versão vigente estão disponíveis em: https://developercertificate.org/

## Como assinar commits

Configure seu nome e e-mail no Git e use a opção `-s` ao criar cada commit:

```bash
git config user.name "Seu Nome"
git config user.email "seu-email@example.com"
git commit -s -m "Descrição da contribuição"
```

O commit deve conter uma linha semelhante a:

`Signed-off-by: Seu Nome <seu-email@example.com>`

A assinatura deve corresponder à pessoa que efetivamente está fazendo a declaração. Não assine por terceiros e não use identidade ou e-mail que não tenha autorização para usar.

## Licença aplicável

- Código-fonte: Apache License 2.0 (`LICENSE`).
- Documentação: Creative Commons Attribution 4.0 International (`LICENSE-DOCS`).

Ao assinar, o contribuinte confirma que pode disponibilizar sua contribuição sob a licença aplicável ao conteúdo enviado. Identifique e documente material de terceiros; não envie conteúdo sem os direitos ou permissões necessários.

## Limites

O DCO é uma declaração de origem e direitos de submissão. Ele não substitui revisão técnica, análise de segurança, regras de governança, nem aconselhamento jurídico. A política poderá ser revisada publicamente à medida que o projeto amadurecer.
