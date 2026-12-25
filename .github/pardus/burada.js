// Takılan sayfada betiklerin hâlâ çalışıp çalışmadığını gösterir (yokla.sh, !site)
console.log('betik burada: ' + document.readyState + ' ' + document.querySelectorAll('*').length + ' öğe, ' + document.styleSheets.length + ' biçim dosyası, gövde ' + (document.body ? document.body.children.length : 'yok'));
setTimeout(() => console.log('betik sonra: zamanlayıcı çalıştı'), 100);
