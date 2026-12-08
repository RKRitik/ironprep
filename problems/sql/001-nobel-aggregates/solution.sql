SELECT subject, COUNT(*) AS prize_count
FROM nobel
GROUP BY subject
ORDER BY prize_count DESC, subject ASC;
