// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx non si avvia: porta 80 già in uso",
    tags: ["nginx", "linux"],
    age: "5 h fa",
    html: `${heading("Problema")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Causa")}<p>Apache era ancora attivo sul server.</p>
      ${heading("Soluzione")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Elencare tutti i container Docker",
    tags: ["docker"],
    age: "ieri",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("A cosa serve")}<p>Mostra tutti i container con il loro stato, anche quelli fermi.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "ieri",
    html: `${heading("Problema")}<p><code>ssh io@server</code> risponde <code>Permission denied (publickey)</code>, anche se la mia chiave è in <code>~/.ssh/authorized_keys</code> sul server.</p>
      ${heading("Soluzione")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Rinnovare un certificato Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 giorni fa",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("A cosa serve")}<p>Rinnova i certificati che scadono tra meno di 30 giorni. Certbot ricarica nginx da solo se l’ha configurato lui.</p>
      ${heading("Buono a sapersi")}<ul><li><code>sudo certbot renew --dry-run</code> fa una prova senza cambiare nulla.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: annullare l'ultimo commit",
    tags: ["git"],
    age: "2 giorni fa",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("A cosa serve")}<p>Toglie l'ultimo commit e ne conserva le modifiche, pronte per un nuovo commit.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: reindirizzare HTTP a HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 giorni fa",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("A cosa serve")}<p>Manda ogni visita su HTTPS. Il certificato va nel blocco <code>listen 443 ssl</code>, con <code>ssl_certificate</code> e <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Svuotare la cache DNS",
    tags: ["dns", "rete"],
    age: "3 giorni fa",
    html: `<p>Su Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>Su Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Corso di reti: il modello OSI",
    tags: ["rete", "corso"],
    age: "4 giorni fa",
    html: `${heading("Riassunto")}<p>Il modello OSI divide la comunicazione di rete in <strong>7 livelli</strong>, dal più fisico al più vicino all'applicazione.</p>
      ${heading("Punti chiave")}<ul><li>Livello 1, fisico: cavi, onde radio</li><li>Livello 2, collegamento dati: Ethernet, indirizzi MAC</li><li>Livello 3, rete: IP, instradamento</li><li>Livello 4, trasporto: TCP e UDP</li><li>Livello 7, applicazione: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Comprimere una cartella",
    tags: ["linux"],
    age: "4 giorni fa",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("A cosa serve")}<p>Crea un archivio compresso della cartella.</p>`,
  },
];
