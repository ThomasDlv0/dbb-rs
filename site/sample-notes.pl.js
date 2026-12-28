// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx nie startuje: port 80 już zajęty",
    tags: ["nginx", "linux"],
    age: "5 godz. temu",
    html: `${heading("Problem")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Przyczyna")}<p>Na serwerze wciąż działał Apache.</p>
      ${heading("Rozwiązanie")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Wyświetlić wszystkie kontenery Dockera",
    tags: ["docker"],
    age: "wczoraj",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Do czego służy")}<p>Pokazuje wszystkie kontenery z ich stanem, także zatrzymane.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "wczoraj",
    html: `${heading("Problem")}<p><code>ssh ja@serwer</code> odpowiada <code>Permission denied (publickey)</code>, choć mój klucz jest na serwerze w <code>~/.ssh/authorized_keys</code>.</p>
      ${heading("Rozwiązanie")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Odnowić certyfikat Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 dni temu",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Do czego służy")}<p>Odnawia certyfikaty, które wygasają za mniej niż 30 dni. Certbot sam przeładowuje nginx, jeśli to on go skonfigurował.</p>
      ${heading("Warto wiedzieć")}<ul><li><code>sudo certbot renew --dry-run</code> robi próbę, niczego nie zmieniając.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: cofnąć ostatni commit",
    tags: ["git"],
    age: "2 dni temu",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Do czego służy")}<p>Usuwa ostatni commit i zachowuje jego zmiany, gotowe do nowego commita.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: przekierować HTTP na HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 dni temu",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Do czego służy")}<p>Kieruje każdą wizytę na HTTPS. Certyfikat trafia do bloku <code>listen 443 ssl</code>, z <code>ssl_certificate</code> i <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Wyczyścić pamięć podręczną DNS",
    tags: ["dns", "sieć"],
    age: "3 dni temu",
    html: `<p>Na Macu:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>W Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Kurs sieci: model OSI",
    tags: ["sieć", "kurs"],
    age: "4 dni temu",
    html: `${heading("Podsumowanie")}<p>Model OSI dzieli komunikację w sieci na <strong>7 warstw</strong>, od najbardziej fizycznej do najbliższej aplikacji.</p>
      ${heading("Najważniejsze punkty")}<ul><li>Warstwa 1, fizyczna: kable, fale radiowe</li><li>Warstwa 2, łącza danych: Ethernet, adresy MAC</li><li>Warstwa 3, sieciowa: IP, routing</li><li>Warstwa 4, transportowa: TCP i UDP</li><li>Warstwa 7, aplikacji: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Skompresować folder",
    tags: ["linux"],
    age: "4 dni temu",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Do czego służy")}<p>Tworzy skompresowane archiwum folderu.</p>`,
  },
];
