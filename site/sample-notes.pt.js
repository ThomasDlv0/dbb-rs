// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "O Nginx não inicia: porta 80 já em uso",
    tags: ["nginx", "linux"],
    age: "há 5 h",
    html: `${heading("Problema")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Causa")}<p>O Apache ainda estava rodando no servidor.</p>
      ${heading("Solução")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Listar todos os contêineres do Docker",
    tags: ["docker"],
    age: "ontem",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Para que serve")}<p>Mostra todos os contêineres com o status deles, até os parados.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "ontem",
    html: `${heading("Problema")}<p><code>ssh eu@servidor</code> responde <code>Permission denied (publickey)</code>, mesmo com minha chave em <code>~/.ssh/authorized_keys</code> no servidor.</p>
      ${heading("Solução")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Renovar um certificado Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "há 2 dias",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Para que serve")}<p>Renova os certificados que vencem em menos de 30 dias. O Certbot recarrega o nginx sozinho se foi ele que o configurou.</p>
      ${heading("Bom saber")}<ul><li><code>sudo certbot renew --dry-run</code> faz um teste sem mudar nada.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: desfazer o último commit",
    tags: ["git"],
    age: "há 2 dias",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Para que serve")}<p>Remove o último commit e mantém as alterações, prontas para um novo commit.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: redirecionar HTTP para HTTPS",
    tags: ["nginx", "ssl"],
    age: "há 3 dias",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Para que serve")}<p>Leva cada visita para HTTPS. O certificado vai no bloco <code>listen 443 ssl</code>, com <code>ssl_certificate</code> e <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Limpar o cache DNS",
    tags: ["dns", "rede"],
    age: "há 3 dias",
    html: `<p>No Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>No Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Aula de redes: o modelo OSI",
    tags: ["rede", "aula"],
    age: "há 4 dias",
    html: `${heading("Resumo")}<p>O modelo OSI divide a comunicação em rede em <strong>7 camadas</strong>, da mais física à mais próxima da aplicação.</p>
      ${heading("Pontos principais")}<ul><li>Camada 1, física: cabos, ondas de rádio</li><li>Camada 2, enlace: Ethernet, endereços MAC</li><li>Camada 3, rede: IP, roteamento</li><li>Camada 4, transporte: TCP e UDP</li><li>Camada 7, aplicação: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Compactar uma pasta",
    tags: ["linux"],
    age: "há 4 dias",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Para que serve")}<p>Cria um arquivo compactado da pasta.</p>`,
  },
];
