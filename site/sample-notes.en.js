// Comme sample-notes.fr.js, en anglais.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx won't start: port 80 already in use",
    tags: ["nginx", "linux"],
    age: "5 h ago",
    html: `${heading("Problem")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Cause")}<p>Apache was still running on the server.</p>
      ${heading("Fix")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "List all Docker containers",
    tags: ["docker"],
    age: "yesterday",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("What it does")}<p>Shows every container, even stopped ones, with its status.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "yesterday",
    html: `${heading("Problem")}<p><code>ssh me@server</code> answers <code>Permission denied (publickey)</code>, even though my key is in <code>~/.ssh/authorized_keys</code> on the server.</p>
      ${heading("Fix")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Renew a Let's Encrypt certificate",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 days ago",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("What it does")}<p>Renews the certificates that expire in less than 30 days. Certbot reloads nginx by itself if it set it up.</p>
      ${heading("Good to know")}<ul><li><code>sudo certbot renew --dry-run</code> tests without changing anything.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: undo the last commit",
    tags: ["git"],
    age: "2 days ago",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("What it does")}<p>Removes the last commit and keeps its changes, ready to be committed again.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: redirect HTTP to HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 days ago",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("What it does")}<p>Sends every visit to HTTPS. The certificate goes in the <code>listen 443 ssl</code> block, with <code>ssl_certificate</code> and <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Flush the DNS cache",
    tags: ["dns", "network"],
    age: "3 days ago",
    html: `<p>On Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>On Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Networking course: the OSI model",
    tags: ["network", "course"],
    age: "4 days ago",
    html: `${heading("Summary")}<p>The OSI model splits network communication into <strong>7 layers</strong>, from the most physical to the closest to the application.</p>
      ${heading("Key points")}<ul><li>Layer 1, physical: cables, radio waves</li><li>Layer 2, data link: Ethernet, MAC addresses</li><li>Layer 3, network: IP, routing</li><li>Layer 4, transport: TCP and UDP</li><li>Layer 7, application: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Compress a folder",
    tags: ["linux"],
    age: "4 days ago",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("What it does")}<p>Creates a compressed archive of the folder.</p>`,
  },
];
