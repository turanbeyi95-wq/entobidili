local d = {}
local x = 12345
for i = 1, 1000000 do
  x = (x * 1103515245 + 12345) % 2147483648
  d[#d + 1] = x
end
table.sort(d)
print(d[1], d[500001], d[#d])
