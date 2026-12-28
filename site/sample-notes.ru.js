// Écrit par scripts/languages.py, à partir de sample-notes.en.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx не запускается: порт 80 уже занят",
    tags: ["nginx", "linux"],
    age: "5 ч назад",
    html: `${heading("Проблема")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Причина")}<p>На сервере ещё работал Apache.</p>
      ${heading("Решение")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Показать все контейнеры Docker",
    tags: ["docker"],
    age: "вчера",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("Для чего это")}<p>Показывает все контейнеры с их состоянием, даже остановленные.</p>`,
  },
  {
    kind: "fix",
    title: "SSH: Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "вчера",
    html: `${heading("Проблема")}<p><code>ssh me@server</code> отвечает <code>Permission denied (publickey)</code>, хотя мой ключ есть на сервере в <code>~/.ssh/authorized_keys</code>.</p>
      ${heading("Решение")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Обновить сертификат Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "2 дня назад",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("Для чего это")}<p>Обновляет сертификаты, срок которых истекает меньше чем через 30 дней. Certbot сам перезагружает nginx, если он его настраивал.</p>
      ${heading("Полезно знать")}<ul><li><code>sudo certbot renew --dry-run</code> делает пробный запуск, ничего не меняя.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git: отменить последний коммит",
    tags: ["git"],
    age: "2 дня назад",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("Для чего это")}<p>Убирает последний коммит и сохраняет его изменения, готовые к новому коммиту.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx: перенаправить HTTP на HTTPS",
    tags: ["nginx", "ssl"],
    age: "3 дня назад",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("Для чего это")}<p>Направляет каждый запрос на HTTPS. Сертификат указывают в блоке <code>listen 443 ssl</code> с помощью <code>ssl_certificate</code> и <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Очистить кэш DNS",
    tags: ["dns", "сеть"],
    age: "3 дня назад",
    html: `<p>На Mac:</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>В Windows:</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Конспект по сетям: модель OSI",
    tags: ["сеть", "конспект"],
    age: "4 дня назад",
    html: `${heading("Кратко")}<p>Модель OSI делит сетевое взаимодействие на <strong>7 уровней</strong>, от самого физического до самого близкого к приложению.</p>
      ${heading("Главное")}<ul><li>Уровень 1, физический: кабели, радиоволны</li><li>Уровень 2, канальный: Ethernet, MAC-адреса</li><li>Уровень 3, сетевой: IP, маршрутизация</li><li>Уровень 4, транспортный: TCP и UDP</li><li>Уровень 7, прикладной: HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Сжать папку",
    tags: ["linux"],
    age: "4 дня назад",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">folder/</i>')}
      ${heading("Для чего это")}<p>Создаёт сжатый архив папки.</p>`,
  },
];
