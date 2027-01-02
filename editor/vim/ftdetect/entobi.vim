" Entobi dosyalarını tanı: Vim'in yerleşik *.ent → DTD eşlemesini geçersiz kıl.
augroup filetypedetect
  autocmd! BufNewFile,BufRead *.ent setlocal filetype=entobi
augroup END
