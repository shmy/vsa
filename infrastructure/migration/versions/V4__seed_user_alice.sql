INSERT INTO users (id, account, password)
    VALUES (834790640019723878, 'alice', '$argon2id$v=19$m=19456,t=2,p=1$FjNqEtBUOLHkHGXFAQzy5A$DW2++ah6AMXBtCt6nz2L3RStD40sQmEpIM8U+o3egKY')
    ON CONFLICT (account) DO NOTHING;