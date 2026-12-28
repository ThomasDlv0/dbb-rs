// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx не запускається: порт 80 уже зайнятий",
    tags: ["nginx", "linux"],
    age: "5 год тому",
    html: `${heading("Проблема")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Причина")}<p>На сервері ще працював Apache.</p>
      ${heading("Рішення")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Показати всі контейнери Docker",
    tags: ["docker"],
    age: "учора",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Для чого це")}<p>Показує всі контейнери з їхнім станом, навіть зупинені.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "учора",
    html: `${heading("Проблема")}<p><code>ssh me@server</code> відповідає <code>Permission denied (publickey)</code>, хоча мій ключ є на сервері в <code>~/.ssh/authorized_keys</code>.</p>
      ${heading("Рішення")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Оновити сертифікат Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 дні тому",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Для чого це")}<p>Оновлює сертифікати, термін дії яких спливає менш ніж за 30 днів. Certbot сам перезавантажує nginx, якщо він його налаштовував.</p>
      ${heading("Корисно знати")}<ul><li><code>sudo certbot renew --dry-run</code> робить пробний запуск, нічого не змінюючи.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: скасувати останній коміт",
    tags: ["git"],
    age: "2 дні тому",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Для чого це")}<p>Прибирає останній коміт і зберігає його зміни, готові до нового коміту.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: перенаправити HTTP на HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 дні тому",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Для чого це")}<p>Спрямовує кожен запит на HTTPS. Сертифікат вказують у блоці <code>listen 443 ssl</code> за допомогою <code>ssl_certificate</code> і <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Очистити кеш DNS",
    tags: ["dns", "мережа"],
    age: "3 дні тому",
    html: `<p>На Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>У Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Конспект із мереж: модель OSI",
    tags: ["мережа", "конспект"],
    age: "4 дні тому",
    html: `${heading("Коротко")}<p>Модель OSI ділить мережеву взаємодію на <strong>7 рівнів</strong>, від найбільш фізичного до найближчого до програми.</p>
      ${heading("Головне")}<ul><li>Рівень 1, фізичний: кабелі, радіохвилі</li><li>Рівень 2, канальний: Ethernet, MAC-адреси</li><li>Рівень 3, мережевий: IP, маршрутизація</li><li>Рівень 4, транспортний: TCP і UDP</li><li>Рівень 7, прикладний: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Стиснути папку",
    tags: ["linux"],
    age: "4 дні тому",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Для чого це")}<p>Створює стиснутий архів папки.</p>`,
  },
];
