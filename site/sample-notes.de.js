// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx startet nicht: Port 80 schon belegt",
    tags: ["nginx", "linux"],
    age: "vor 5 Std.",
    html: `${heading("Problem")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Ursache")}<p>Auf dem Server lief noch Apache.</p>
      ${heading("Lösung")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Alle Docker-Container auflisten",
    tags: ["docker"],
    age: "gestern",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Wozu es dient")}<p>Zeigt alle Container mit ihrem Status, auch die gestoppten.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "gestern",
    html: `${heading("Problem")}<p><code>ssh ich@server</code> antwortet <code>Permission denied (publickey)</code>, obwohl mein Schlüssel auf dem Server in <code>~/.ssh/authorized_keys</code> steht.</p>
      ${heading("Lösung")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Let's-Encrypt-Zertifikat erneuern",
    tags: ["ssl", "certbot", "nginx"],
    age: "vor 2 Tagen",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Wozu es dient")}<p>Erneuert die Zertifikate, die in weniger als 30 Tagen ablaufen. Certbot lädt nginx selbst neu, wenn es nginx eingerichtet hat.</p>
      ${heading("Gut zu wissen")}<ul><li><code>sudo certbot renew --dry-run</code> testet, ohne etwas zu ändern.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: letzten Commit rückgängig machen",
    tags: ["git"],
    age: "vor 2 Tagen",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Wozu es dient")}<p>Entfernt den letzten Commit und behält seine Änderungen, bereit für einen neuen Commit.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: HTTP auf HTTPS umleiten",
    tags: ["nginx", "ssl"],
    age: "vor 3 Tagen",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Wozu es dient")}<p>Leitet jeden Besuch auf HTTPS um. Das Zertifikat kommt in den Block <code>listen 443 ssl</code>, mit <code>ssl_certificate</code> und <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "DNS-Cache leeren",
    tags: ["dns", "netzwerk"],
    age: "vor 3 Tagen",
    html: `<p>Auf dem Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>Unter Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Netzwerkkurs: das OSI-Modell",
    tags: ["netzwerk", "kurs"],
    age: "vor 4 Tagen",
    html: `${heading("Zusammenfassung")}<p>Das OSI-Modell teilt die Kommunikation im Netzwerk in <strong>7 Schichten</strong>, von der physischsten bis zu der, die der Anwendung am nächsten ist.</p>
      ${heading("Kernpunkte")}<ul><li>Schicht 1, Bitübertragung: Kabel, Funkwellen</li><li>Schicht 2, Sicherung: Ethernet, MAC-Adressen</li><li>Schicht 3, Vermittlung: IP, Routing</li><li>Schicht 4, Transport: TCP und UDP</li><li>Schicht 7, Anwendung: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Einen Ordner komprimieren",
    tags: ["linux"],
    age: "vor 4 Tagen",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Wozu es dient")}<p>Erstellt ein komprimiertes Archiv des Ordners.</p>`,
  },
];
