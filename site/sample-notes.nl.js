// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx start niet: poort 80 al in gebruik",
    tags: ["nginx", "linux"],
    age: "5 uur geleden",
    html: `${heading("Probleem")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Oorzaak")}<p>Apache draaide nog op de server.</p>
      ${heading("Oplossing")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Alle Docker-containers tonen",
    tags: ["docker"],
    age: "gisteren",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Waar het voor dient")}<p>Toont alle containers met hun status, ook de gestopte.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "gisteren",
    html: `${heading("Probleem")}<p><code>ssh ik@server</code> antwoordt <code>Permission denied (publickey)</code>, terwijl mijn sleutel op de server in <code>~/.ssh/authorized_keys</code> staat.</p>
      ${heading("Oplossing")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Een Let's Encrypt-certificaat vernieuwen",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 dagen geleden",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Waar het voor dient")}<p>Vernieuwt de certificaten die binnen 30 dagen verlopen. Certbot herlaadt nginx vanzelf als het nginx heeft ingesteld.</p>
      ${heading("Goed om te weten")}<ul><li><code>sudo certbot renew --dry-run</code> test zonder iets te wijzigen.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: de laatste commit ongedaan maken",
    tags: ["git"],
    age: "2 dagen geleden",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Waar het voor dient")}<p>Verwijdert de laatste commit en bewaart de wijzigingen, klaar voor een nieuwe commit.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: HTTP omleiden naar HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 dagen geleden",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Waar het voor dient")}<p>Stuurt elk bezoek naar HTTPS. Het certificaat komt in het blok <code>listen 443 ssl</code>, met <code>ssl_certificate</code> en <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "DNS-cache legen",
    tags: ["dns", "netwerk"],
    age: "3 dagen geleden",
    html: `<p>Op de Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>Op Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Cursus netwerken: het OSI-model",
    tags: ["netwerk", "cursus"],
    age: "4 dagen geleden",
    html: `${heading("Samenvatting")}<p>Het OSI-model verdeelt netwerkcommunicatie in <strong>7 lagen</strong>, van de meest fysieke tot die het dichtst bij de applicatie.</p>
      ${heading("Kernpunten")}<ul><li>Laag 1, fysiek: kabels, radiogolven</li><li>Laag 2, datalink: Ethernet, MAC-adressen</li><li>Laag 3, netwerk: IP, routering</li><li>Laag 4, transport: TCP en UDP</li><li>Laag 7, applicatie: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Een map comprimeren",
    tags: ["linux"],
    age: "4 dagen geleden",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Waar het voor dient")}<p>Maakt een gecomprimeerd archief van de map.</p>`,
  },
];
