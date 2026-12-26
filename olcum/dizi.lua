local toplam = 0
for tur = 0, 9 do
  local d = {}
  for i = 0, 999999 do d[#d + 1] = i end
  for _, x in ipairs(d) do toplam = toplam + x end
end
print(toplam)
