" Entobi dosya türü ayarları (yalnızca bu tampon için).
if exists('b:did_ftplugin')
  finish
endif
let b:did_ftplugin = 1

" Türkçe harfleri sözcük saymak için; renklendirme kalıpları \k ve \<...\> kullanır.
setlocal iskeyword=@,48-57,_
setlocal commentstring=//\ %s
