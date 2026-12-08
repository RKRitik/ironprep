CREATE TABLE nobel (
    yr INTEGER NOT NULL,
    subject TEXT NOT NULL,
    winner TEXT NOT NULL
);

INSERT INTO nobel (yr, subject, winner) VALUES
    (1960, 'Physics', 'Donald A. Glaser'),
    (1960, 'Chemistry', 'Willard F. Libby'),
    (1960, 'Medicine', 'Frank Macfarlane Burnet'),
    (1961, 'Physics', 'Robert Hofstadter'),
    (1961, 'Physics', 'Rudolf Ludwig Mossbauer'),
    (1962, 'Chemistry', 'Max Ferdinand Perutz');
