local t = {}
for i = 1, 1000000 do t[#t + 1] = "x" end
local s = table.concat(t)
print(#s)
local p = {}
for i = 0, 199999 do p[#p + 1] = "öğe" .. i end
local b = table.concat(p, ",")
print(utf8.len(b))
