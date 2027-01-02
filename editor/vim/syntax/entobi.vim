" Entobi sözdizimi (Vim ve Neovim).
" editor/vscode/syntaxes/entobi.tmLanguage.json ile aynı söz dizimi kurallarını izler.
" Türkçe harfler: Vim/Neovim'in \a, \u, [[:alpha:]] ve \p{L} sınıfları ASCII ile
" sınırlıdır; iskeyword'de @ kullanıldığında \k ve \<...\> UTF-8 harfleri de tanır.
if exists('b:current_syntax')
  finish
endif

setlocal iskeyword=@,48-57,_

let s:on   = '\%(\k\|\.\)\@<!'   " öncesinde ad harfi ya da nokta yok
let s:son  = '\k\@!'             " ardından ad harfi yok
let s:sonn = '\%(\k\|\.\)\@!'    " ardından ad harfi ya da nokta yok
let s:lu   = '[A-ZÇĞİÖŞÜÂÎÛ]'
let s:LU   = '[A-ZÇĞİÖŞÜÂÎÛ0-9_]'

" '/' ayırıcısı arka izleme (\@<!) için eski düzenli ifade motorunu seçer;
" başka ayırıcılar NFA motoruna zorlar ve \@ işlecini reddeder.
function! s:esles(grup, kalip, ...) abort
  execute 'syn match ' . a:grup . ' /' . substitute(a:kalip, '/', '\\/', 'g') . '/' . (a:0 ? ' ' . a:1 : '')
endfunction

function! s:kelime(grup, kelimeler) abort
  for k in a:kelimeler
    call s:esles(a:grup, '\m' . s:on . k . s:sonn)
  endfor
endfunction

" --- Genel adlar ve işleçler (sonra gelen özel kurallar bunları ezer) --------
call s:esles('entobiVar', '\m' . s:on . '\k\+')
call s:esles('entobiTypeName', '\m' . s:on . s:lu . '\k*')
call s:esles('entobiConstant', '\m' . s:on . s:lu . s:LU . '\+' . s:son)
call s:esles('entobiCall', '\m' . s:on . '\k\+\ze\s*(')
call s:esles('entobiWildcard', '\m' . s:on . '_' . s:son)

syn match entobiOperator '\m='
syn match entobiOperator '\m[<>]'
syn match entobiOperator '\m[+\-*/%]'
syn match entobiOperator '\m?'
syn match entobiOperator '\m|'
syn match entobiOperator '\m[+\-*/%]='
syn match entobiOperator '\m==\|!=\|<=\|>='
syn match entobiOperator '\m=>\|->\|??'
syn match entobiRange '\m\.\.'
syn match entobiRange '\m\.\.='

" --- Sayılar (geçersiz önce, geçerli sayılar onu ezer) ----------------------
call s:esles('entobiInvalidNumber', '\m' . s:on . '\d\k\+')
call s:esles('entobiNumber', '\m' . s:on . '0[xX][0-9a-fA-F_]\+' . s:son)
call s:esles('entobiNumber', '\m' . s:on . '0[bB][01_]\+' . s:son)
call s:esles('entobiNumber', '\m' . s:on . '\d[0-9_]*\%(\.\d[0-9_]*\%([eE][+-]\?\d[0-9_]*\)\?\|[eE][+-]\?\d[0-9_]*\)\?' . s:son, 'nextgroup=entobiBitUnit skipwhite')
syn match entobiBitUnit '\m\<bit\>' contained

" --- Anahtar kelimeler ------------------------------------------------------
call s:kelime('entobiConditional', ['eğer', 'ise', 'yoksa'])
call s:esles('entobiLoop', '\m' . s:on . 'her' . s:sonn, 'nextgroup=entobiLoopVar skipwhite')
call s:kelime('entobiRepeat', ['döngü', 'iken', 'içinde', 'dur', 'devam'])
call s:kelime('entobiReturn', ['döndür'])
call s:kelime('entobiEnd', ['son'])
call s:kelime('entobiMatch', ['eşle'])
call s:kelime('entobiException', ['dene', 'yakala', 'fırlat', 'fırlatır'])
call s:esles('entobiException', '\m' . s:on . 'yakala' . s:sonn, 'nextgroup=entobiExceptVar skipwhite')
call s:kelime('entobiImport', ['kullan'])
call s:kelime('entobiDecl', ['değişken', 'sabit', 'fonksiyon', 'yapı', 'çeşit', 'arayüz'])
call s:kelime('entobiBool', ['doğru', 'yanlış'])
call s:kelime('entobiNull', ['yok'])
call s:kelime('entobiLogical', ['ve', 'veya', 'değil'])
call s:kelime('entobiSelf', ['öz'])

syn match entobiContract '\m^\s*\%(ister\|sağlar\)\%(\s\+\%(\k\|"\|(\)\)\@='
call s:esles('entobiUnsafe', '\m' . s:on . 'güvensiz\%(\s\+\%(fonksiyon\k\@!\|"\)\)\@=')

" --- Yerleşikler ------------------------------------------------------------
call s:kelime('entobiPrimitive', ['tam8', 'tam16', 'tam32', 'tam', 'bayt', 'doğal16', 'doğal32', 'doğal64', 'ondalık', 'para', 'mantık', 'metin'])
call s:kelime('entobiBuiltinType', ['dizi', 'harita', 'Hata'])
call s:esles('entobiBuiltinType', '\m' . s:on . '\%(dilim\|bellek\|aygıt\)\%(\s*<\)\@=')
call s:kelime('entobiBuiltinConst', ['PI', 'E'])
call s:esles('entobiBuiltinFunc', '\m' . s:on . '\%(rastgeleOndalık\|yazBitişik\|dosyaVarMı\|argümanlar\|geçenSüre\|dosyaEkle\|rastgele\|dosyaOku\|dosyaYaz\|karekök\|doğrula\|enBüyük\|enKüçük\|şimdi\|yaz\|oku\|sin\|cos\|tan\|log\|çık\|uyu\|üs\)' . s:son . '\ze\s*(')

" --- Bildirimler ve bağlamlı adlar ------------------------------------------
call s:esles('entobiDeclFunc', '\m' . s:on . 'fonksiyon' . s:sonn, 'nextgroup=entobiFuncName skipwhite')
syn match entobiFuncName '\m\k\+\ze\s*[(<]' contained
call s:esles('entobiDeclType', '\m' . s:on . '\%(yapı\|çeşit\|arayüz\)' . s:sonn, 'nextgroup=entobiTypeNameDecl skipwhite')
call s:esles('entobiDeclType', '\m' . s:on . 'bitler' . s:sonn . '\%(\s\+\k\+\s*:\)\@=', 'nextgroup=entobiTypeNameDecl skipwhite')
syn match entobiTypeNameDecl '\m\k\+' contained
call s:esles('entobiDeclVar', '\m' . s:on . 'değişken' . s:sonn, 'nextgroup=entobiVarDecl skipwhite')
syn match entobiVarDecl '\m\k\+' contained
call s:esles('entobiDeclConst', '\m' . s:on . 'sabit' . s:sonn)
call s:esles('entobiModifier', '\m' . s:on . '\%(yerleşim\%(\s\+[0-9]\)\@=\|genişler\%(\s*$\|\s\+uygula\|\s*//\)\@=\|büyükUçlu\%(\s\+\%(doğal\|tam\|' . s:lu . '\)\)\@=\|olarak\%(\s\+"\)\@=\)')
call s:esles('entobiModifier', '\m' . s:on . 'uygula' . s:sonn, 'nextgroup=entobiImplementsName skipwhite')
syn match entobiImplementsName '\m\k\+' contained
syn match entobiLoopVar '\m\k\+' contained nextgroup=entobiLoopVarAyirac skipwhite
syn match entobiLoopVarAyirac '\m,' contained nextgroup=entobiLoopVar skipwhite
syn match entobiExceptVar '\m\k\+' contained

" --- Üye erişimi (en geniş önce) --------------------------------------------
syn match entobiMember '\m\.\s*\zs\k\+'
syn match entobiMemberFunc '\m\.\s*\zs\k\+\ze\s*('
call s:esles('entobiMemberType', '\m\.\s*\zs' . s:lu . '\k*')

" --- Metin içi kaçışlar (en geniş önce) -------------------------------------
syn match entobiBadEscape '\m\\.' contained
syn match entobiEscape '\m\\[ntr0\\"{}]' contained
syn match entobiUnicodeEscape '\m\\u{[0-9a-fA-F]\{1,6\}}' contained

" --- Yorumlar ve metinler (en son: // ve /* işleçlerden önce kazanır) -------
syn region entobiComment start='\m//' end='$' contains=NONE
" Vim/Neovim bölgeleri yinelemeli (recursive) iç içe olamaz; skip desenini
" dört düzeye kadar dengeli /* ... */ bloklarını atlayacak şekilde üretiriz.
let s:derinP = '\%(\%(\*/\|/\*\)\@!\_.\)'
let s:derinD = '/\*\%(' . s:derinP . '\)*\*/'
for s:i in range(3)
  let s:derinD = '/\*\%(' . s:derinD . '\|' . s:derinP . '\)*\*/'
endfor
execute 'syn region entobiBlockComment start=+\m/\*+ skip=+\m' . s:derinD . '+ end=+\m\*/+'
syn region entobiString start='\m"' skip='\m\\.' end='\m"' contains=entobiBadEscape,entobiEscape,entobiUnicodeEscape,entobiInterp
syn region entobiInterp start='\m{' end='\m}' contained contains=@entobiIfade
call s:esles('entobiChar', '\m' . s:on . '''\%(\\%(u{[0-9a-fA-F]\+}\|[ntr0\\"''{}])\|[^''\\]\)''')

" --- Renk bağlantıları ------------------------------------------------------
hi def link entobiComment        Comment
hi def link entobiBlockComment   Comment
hi def link entobiString         String
hi def link entobiChar           Character
hi def link entobiUnicodeEscape  SpecialChar
hi def link entobiEscape         SpecialChar
hi def link entobiBadEscape      Error
hi def link entobiNumber         Number
hi def link entobiBitUnit        Type
hi def link entobiInvalidNumber  Error
hi def link entobiDecl           Statement
hi def link entobiDeclVar        Statement
hi def link entobiDeclConst      Statement
hi def link entobiDeclFunc       Statement
hi def link entobiDeclType       Statement
hi def link entobiFuncName       Function
hi def link entobiTypeNameDecl   Type
hi def link entobiVarDecl        Identifier
hi def link entobiModifier       StorageClass
hi def link entobiImplementsName Type
hi def link entobiConditional    Conditional
hi def link entobiLoop           Repeat
hi def link entobiRepeat         Repeat
hi def link entobiLoopVar        Identifier
hi def link entobiLoopVarAyirac  Operator
hi def link entobiReturn         Statement
hi def link entobiEnd            Statement
hi def link entobiMatch          Statement
hi def link entobiException      Exception
hi def link entobiExceptVar      Identifier
hi def link entobiImport         Include
hi def link entobiBool           Boolean
hi def link entobiNull           Constant
hi def link entobiLogical        Operator
hi def link entobiSelf           Special
hi def link entobiContract       PreCondit
hi def link entobiUnsafe         Special
hi def link entobiPrimitive      Type
hi def link entobiBuiltinType    Type
hi def link entobiBuiltinConst   Constant
hi def link entobiBuiltinFunc    Function
hi def link entobiRange          Operator
hi def link entobiOperator       Operator
hi def link entobiMemberFunc     Function
hi def link entobiMemberType     Type
hi def link entobiMember         Identifier
hi def link entobiConstant       Constant
hi def link entobiTypeName       Type
hi def link entobiCall           Function
hi def link entobiWildcard       Special
hi def link entobiVar            Identifier

" nextgroup ile yalnızca bağlam içinde gelen gruplar kümeye girmez; yoksa
" metin içi ifadelerde (\{...\}) bağımsız olarak eşleşirler.
syn cluster entobiIfade contains=entobiComment,entobiBlockComment,entobiString,entobiInterp,entobiChar,entobiBadEscape,entobiEscape,entobiUnicodeEscape,entobiInvalidNumber,entobiNumber,entobiDecl,entobiDeclVar,entobiDeclConst,entobiDeclFunc,entobiDeclType,entobiModifier,entobiConditional,entobiLoop,entobiRepeat,entobiReturn,entobiEnd,entobiMatch,entobiException,entobiImport,entobiBool,entobiNull,entobiLogical,entobiSelf,entobiContract,entobiUnsafe,entobiPrimitive,entobiBuiltinType,entobiBuiltinConst,entobiBuiltinFunc,entobiRange,entobiOperator,entobiMemberFunc,entobiMemberType,entobiMember,entobiConstant,entobiTypeName,entobiCall,entobiWildcard,entobiVar

let b:current_syntax = 'entobi'
