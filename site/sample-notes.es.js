// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx no arranca: el puerto 80 ya está en uso",
    tags: ["nginx", "linux"],
    age: "hace 5 h",
    html: `${heading("Problema")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Causa")}<p>Apache seguía funcionando en el servidor.</p>
      ${heading("Solución")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Listar todos los contenedores Docker",
    tags: ["docker"],
    age: "ayer",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Para qué sirve")}<p>Muestra todos los contenedores con su estado, incluso los parados.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "ayer",
    html: `${heading("Problema")}<p><code>ssh yo@servidor</code> responde <code>Permission denied (publickey)</code>, aunque mi clave está en <code>~/.ssh/authorized_keys</code> en el servidor.</p>
      ${heading("Solución")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Renovar un certificado de Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "hace 2 días",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Para qué sirve")}<p>Renueva los certificados que caducan en menos de 30 días. Certbot recarga nginx por sí solo si lo configuró él.</p>
      ${heading("Conviene saber")}<ul><li><code>sudo certbot renew --dry-run</code> hace una prueba sin cambiar nada.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: deshacer el último commit",
    tags: ["git"],
    age: "hace 2 días",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Para qué sirve")}<p>Quita el último commit y conserva sus cambios, listos para otro commit.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: redirigir HTTP a HTTPS",
    tags: ["nginx", "ssl"],
    age: "hace 3 días",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Para qué sirve")}<p>Envía cada visita a HTTPS. El certificado va en el bloque <code>listen 443 ssl</code>, con <code>ssl_certificate</code> y <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Vaciar la caché DNS",
    tags: ["dns", "red"],
    age: "hace 3 días",
    html: `<p>En Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>En Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Curso de redes: el modelo OSI",
    tags: ["red", "curso"],
    age: "hace 4 días",
    html: `${heading("Resumen")}<p>El modelo OSI divide la comunicación en red en <strong>7 capas</strong>, de la más física a la más cercana a la aplicación.</p>
      ${heading("Puntos clave")}<ul><li>Capa 1, física: cables, ondas de radio</li><li>Capa 2, enlace de datos: Ethernet, direcciones MAC</li><li>Capa 3, red: IP, enrutamiento</li><li>Capa 4, transporte: TCP y UDP</li><li>Capa 7, aplicación: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Comprimir una carpeta",
    tags: ["linux"],
    age: "hace 4 días",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Para qué sirve")}<p>Crea un archivo comprimido de la carpeta.</p>`,
  },
];
