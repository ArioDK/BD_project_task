CREATE TABLE student_normatives (
    student_id INT NOT NULL,
    norm_id INT NOT NULL,
    pass_date TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    result INT NOT NULL,
    PRIMARY KEY (student_id, norm_id, pass_date),
    FOREIGN KEY (student_id) REFERENCES student (student_id),
    FOREIGN KEY (norm_id) REFERENCES normatives (norm_id)
);
