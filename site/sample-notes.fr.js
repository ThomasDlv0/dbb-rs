// Les fiches d'exemple de la démo, de la dernière consultée à la plus ancienne. `code` et `heading`
// viennent de demo.js.
window.dbb.sampleNotes = ({ code, heading }) => [
  {
    kind: "fix",
    title: "Nginx ne démarre pas : port 80 déjà utilisé",
    tags: ["nginx", "linux"],
    age: "il y a 5 h",
    html: `${heading("Problème")}<p><code>bind() to 0.0.0.0:80 failed (98: Address already in use)</code></p>
      ${heading("Cause")}<p>Apache tournait encore sur le serveur.</p>
      ${heading("Solution")}${code("bash", '<i class="cmd">sudo</i> <i class="cmd">lsof</i> <i class="flag">-i</i> <i class="num">:80</i>\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">disable</i> <i class="flag">--now</i> apache2\n<i class="cmd">sudo</i> <i class="cmd">systemctl</i> <i class="sub">restart</i> nginx')}`,
  },
  {
    kind: "snippet",
    title: "Lister tous les conteneurs Docker",
    tags: ["docker"],
    age: "hier",
    html: `${code("bash", '<i class="cmd">docker</i> <i class="sub">ps</i> <i class="flag">-a</i> <i class="flag">--format</i> <i class="str">\'table {{.Names}}\\t{{.Status}}\'</i>')}
      ${heading("À quoi ça sert")}<p>Voir tous les conteneurs, même arrêtés, avec leur état.</p>`,
  },
  {
    kind: "fix",
    title: "SSH : Permission denied (publickey)",
    tags: ["ssh", "linux"],
    age: "hier",
    html: `${heading("Problème")}<p><code>ssh moi@serveur</code> répond <code>Permission denied (publickey)</code>, alors que ma clé est bien dans <code>~/.ssh/authorized_keys</code> sur le serveur.</p>
      ${heading("Solution")}${code("bash", '<i class="cmd">chmod</i> <i class="num">700</i> <i class="str">~/.ssh</i>\n<i class="cmd">chmod</i> <i class="num">600</i> <i class="str">~/.ssh/authorized_keys</i>')}`,
  },
  {
    kind: "snippet",
    title: "Renouveler un certificat Let's Encrypt",
    tags: ["ssl", "certbot", "nginx"],
    age: "il y a 2 jours",
    html: `${code("bash", '<i class="cmd">sudo</i> <i class="cmd">certbot</i> <i class="sub">renew</i>')}
      ${heading("À quoi ça sert")}<p>Renouvelle les certificats qui expirent dans moins de 30 jours. Certbot recharge nginx tout seul s'il l'a configuré.</p>
      ${heading("À savoir")}<ul><li><code>sudo certbot renew --dry-run</code> teste sans rien changer.</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Git : annuler le dernier commit",
    tags: ["git"],
    age: "il y a 2 jours",
    html: `${code("bash", '<i class="cmd">git</i> <i class="sub">reset</i> <i class="flag">--soft</i> HEAD~1')}
      ${heading("À quoi ça sert")}<p>Retire le dernier commit et garde ses modifications, prêtes à être committées de nouveau.</p>`,
  },
  {
    kind: "snippet",
    title: "Nginx : rediriger HTTP vers HTTPS",
    tags: ["nginx", "ssl"],
    age: "il y a 3 jours",
    html: `${code("nginx", "server {\n  listen 80;\n  return 301 https://$host$request_uri;\n}", false)}
      ${heading("À quoi ça sert")}<p>Envoie toutes les visites en HTTPS. Le certificat se déclare dans le bloc <code>listen 443 ssl</code>, avec <code>ssl_certificate</code> et <code>ssl_certificate_key</code>.</p>`,
  },
  {
    kind: "snippet",
    title: "Vider le cache DNS",
    tags: ["dns", "réseau"],
    age: "il y a 3 jours",
    html: `<p>Sur Mac :</p>${code("bash", '<i class="cmd">sudo</i> <i class="cmd">dscacheutil</i> <i class="flag">-flushcache</i><i class="op">;</i> <i class="cmd">sudo</i> <i class="cmd">killall</i> <i class="flag">-HUP</i> mDNSResponder')}
      <p>Sous Windows :</p>${code("cmd", '<i class="cmd">ipconfig</i> <i class="flag">/flushdns</i>')}`,
  },
  {
    kind: "note",
    title: "Cours réseau : le modèle OSI",
    tags: ["réseau", "cours"],
    age: "il y a 4 jours",
    html: `${heading("Résumé")}<p>Le modèle OSI découpe une communication réseau en <strong>7 couches</strong>, de la plus matérielle à la plus proche de l'application.</p>
      ${heading("Points clés")}<ul><li>Couche 1, physique : câbles, ondes</li><li>Couche 2, liaison : Ethernet, adresses MAC</li><li>Couche 3, réseau : IP, routage</li><li>Couche 4, transport : TCP et UDP</li><li>Couche 7, application : HTTP, DNS, SSH</li></ul>`,
  },
  {
    kind: "snippet",
    title: "Compresser un dossier",
    tags: ["linux"],
    age: "il y a 4 jours",
    html: `${code("bash", '<i class="cmd">tar</i> <i class="flag">-czf</i> archive.tar.gz <i class="str">dossier/</i>')}
      ${heading("À quoi ça sert")}<p>Crée une archive compressée du dossier.</p>`,
  },
];
